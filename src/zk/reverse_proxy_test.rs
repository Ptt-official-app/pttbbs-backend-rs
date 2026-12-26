//! `go_proxy_test` compares more of this with the Go version.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use axum::body::{Body, Bytes, to_bytes};
use axum::http::header::{HeaderName, HeaderValue};
use axum::http::{Request, StatusCode, Version};
use mongodb::bson::{Document, doc};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tonic::codegen::tokio_stream;

use super::reverse_proxy::Response;
use super::{ZkProxy, new_zk_link_verify_proxy, new_zk_proxy};
use crate::oidcop::testinit::{PackageTestState, setup_test};
use crate::testutil::raw_http::{Message, RawUpstream, Reply};
use crate::testutil::{block_on, mongo_database, poll_once_and_drop, wait_until};
use crate::types::{ZK_PREFIX, ZK_RESPONSE_HEADER_TIMEOUT_TS};

pub(super) const PEER: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
pub(super) const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";

/// A proxy and its upstream.
pub(super) struct TestProxy {
    pub(super) upstream: RawUpstream,
    pub(super) proxy: ZkProxy,
    _config: ConfigGuard,
    _state: PackageTestState,
}

/// Puts the config back.
struct ConfigGuard;

impl Drop for ConfigGuard {
    fn drop(&mut self) {
        ZK_PREFIX.reset();
        ZK_RESPONSE_HEADER_TIMEOUT_TS.reset();
    }
}

impl TestProxy {
    pub(super) fn start(path: &str, new_proxy: fn() -> ZkProxy) -> Self {
        let state = setup_test();
        let config = ConfigGuard;
        let upstream = RawUpstream::start();
        ZK_PREFIX.set(format!("http://{}{path}", upstream.address));
        ZK_RESPONSE_HEADER_TIMEOUT_TS.set(1);
        TestProxy {
            upstream,
            proxy: new_proxy(),
            _config: config,
            _state: state,
        }
    }

    fn set_reply(&self, parts: &[&str], closes: bool) {
        let parts = parts.iter().map(|part| part.as_bytes().to_vec()).collect();
        self.upstream.set_reply(Reply {
            parts,
            closes,
            ..Reply::default()
        });
    }

    fn send(&self, request: Request<Body>) -> Response {
        block_on(self.proxy.handle(request, PEER, Some("SYSOP".into())))
    }

    /// Sends a request whose answer does not matter, and returns what the upstream got.
    fn upstream_gets(&self, request: Request<Body>) -> Message {
        self.set_reply(&[OK], false);
        self.send(request);
        let [message] = self.upstream.received().try_into().unwrap();
        message
    }
}

fn get(target: &str) -> Request<Body> {
    Request::get(target).body(Body::empty()).unwrap()
}

pub(super) fn post(body: impl Into<Body>) -> Request<Body> {
    Request::post("/").body(body.into()).unwrap()
}

fn body_of(response: Response) -> Result<Bytes, axum::Error> {
    block_on(to_bytes(response.into_body(), usize::MAX))
}

/// The headers of a message as lines.
fn header_lines(message: &Message) -> Vec<String> {
    let headers = message.headers.iter();
    headers
        .filter(|(name, _)| name != "accept")
        .map(|(name, value)| format!("{name}: {value}"))
        .collect()
}

#[test]
fn only_headers_for_the_verifier_are_sent() {
    let test = TestProxy::start("", new_zk_proxy);
    let mut request = get("/a");
    for (name, value) in [
        ("host", "client.test"),
        ("x-a", "1"),
        ("x-b", "2"),
        ("x-a", "3"),
        ("authorization", "Bearer x"),
        ("cookie", "a=b"),
        ("x-csrftoken", "x"),
        ("connection", "X-Listed, keep-alive"),
        ("connection", "x-listed-too"),
        ("x-listed", "1"),
        ("x-listed-too", "1"),
        ("keep-alive", "timeout=5"),
        ("proxy-connection", "keep-alive"),
        ("proxy-authenticate", "a"),
        ("proxy-authorization", "b"),
        ("te", "gzip"),
        ("trailer", "X-T"),
        ("transfer-encoding", "chunked"),
        ("upgrade", "websocket"),
        ("forwarded", "for=10.0.0.1"),
        ("x-forwarded-for", "10.0.0.1"),
        ("x-forwarded-host", "evil.test"),
        ("x-forwarded-proto", "https"),
        ("accept-encoding", "br"),
    ] {
        let name = HeaderName::from_static(name);
        request
            .headers_mut()
            .append(name, HeaderValue::from_static(value));
    }
    let received = test.upstream_gets(request);
    assert_eq!(received.start, "GET /a HTTP/1.1");
    let expected = [
        "accept-encoding: br",
        "host: client.test",
        "x-a: 1",
        "x-a: 3",
        "x-b: 2",
        "x-forwarded-for: 192.0.2.1",
        "x-forwarded-host: client.test",
        "x-forwarded-proto: http",
    ];
    assert_eq!(header_lines(&received), expected);
}

#[test]
fn a_mapped_peer_address_is_written_as_ipv4() {
    let test = TestProxy::start("", new_zk_proxy);
    test.set_reply(&[OK], false);
    let peer = IpAddr::V6(Ipv4Addr::new(192, 0, 2, 1).to_ipv6_mapped());
    block_on(test.proxy.handle(get("/"), peer, None));
    let received = test.upstream.received();
    assert_eq!(received[0].header("x-forwarded-for"), "192.0.2.1");
}

#[test]
fn the_target_is_added_to_the_prefix() {
    let test = TestProxy::start("/base/?z=1", new_zk_proxy);
    for (target, expected) in [
        ("/", "/base/?z=1"),
        ("/v1/zk/challenge/a%2Fb", "/base/v1/zk/challenge/a%2Fb?z=1"),
        ("/a?b=c&b=%2f", "/base/a?z=1&b=c&b=%2f"),
        // Parameters that Go cannot read are dropped, and the others are sorted.
        ("/a?c=1&b=2;d=3&a=+%20", "/base/a?z=1&a=++&c=1"),
        ("/a?b=%zz&a=1", "/base/a?z=1&a=1"),
    ] {
        let received = test.upstream_gets(get(target));
        assert_eq!(received.start, format!("GET {expected} HTTP/1.1"));
    }
}

#[test]
fn a_target_that_cannot_be_sent_as_it_is_is_refused() {
    let test = TestProxy::start("", new_zk_proxy);
    test.set_reply(&[OK], false);
    for target in ["/a%zz", "/a/../b", "/a/./b", "/a?b='"] {
        let response = test.send(get(target));
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY, "{target}");
        assert_eq!(body_of(response).unwrap(), "", "{target}");
    }
    assert!(test.upstream.received().is_empty());
}

#[test]
fn a_body_is_sent_in_the_form_it_came_in() {
    let test = TestProxy::start("", new_zk_proxy);
    let large = "0123456789abcdef".repeat(200_000);
    let received = test.upstream_gets(post(large.clone()));
    assert_eq!(received.header("content-length"), large.len().to_string());
    assert!(received.body == large.as_bytes());

    let chunks = tokio_stream::iter(["ab", "c"].map(Ok::<_, std::io::Error>));
    let received = test.upstream_gets(post(Body::from_stream(chunks)));
    assert_eq!(received.header("transfer-encoding"), "chunked");
    assert_eq!(received.header("content-length"), "");
    assert_eq!(received.body, b"abc");

    let received = test.upstream_gets(post(""));
    assert_eq!(received.header("content-length"), "0");
    let received = test.upstream_gets(get("/"));
    assert_eq!(received.header("content-length"), "");

    let received = test.upstream_gets(post(Body::from_stream(tokio_stream::empty::<
        Result<Bytes, std::io::Error>,
    >())));
    assert_eq!(received.header("transfer-encoding"), "chunked");
    assert_eq!(received.header("content-length"), "");
    assert_eq!(received.body, b"");
}

#[test]
fn an_answer_is_passed_on_without_headers_for_the_upstream_only() {
    let test = TestProxy::start("", new_zk_proxy);
    let reply = "HTTP/1.0 302 Some Text\r\nLocation: /b\r\nX-A: 1\r\nX-A: 2\r\n\
        Connection: x-listed\r\nX-Listed: 1\r\nKeep-Alive: a\r\nUpgrade: b\r\n\
        Set-Cookie: a=b\r\nSet-Cookie: c=d\r\nAccess-Control-Allow-Origin: *\r\n\
        Access-Control-Allow-Methods: GET\r\nAccess-Control-Allow-Headers: x\r\n\
        Access-Control-Allow-Credentials: true\r\nAccess-Control-Max-Age: 1\r\n\
        Content-Length: 2\r\n\r\nok";
    test.set_reply(&[reply], false);
    let response = test.send(get("/"));
    assert_eq!(response.status(), StatusCode::FOUND);
    assert_eq!(response.version(), Version::HTTP_11);
    assert!(response.extensions().is_empty());
    let headers = response.headers().iter();
    let mut headers: Vec<String> = headers
        .map(|(name, value)| format!("{name}: {}", value.to_str().unwrap()))
        .collect();
    headers.sort();
    let expected = [
        "access-control-max-age: 1",
        "content-length: 2",
        "location: /b",
        "x-a: 1",
        "x-a: 2",
    ];
    assert_eq!(headers, expected);
    assert_eq!(body_of(response).unwrap(), "ok");
}

#[test]
fn the_lengths_of_answers_without_a_body_are_dropped() {
    let test = TestProxy::start("", new_zk_proxy);
    let reply = "HTTP/1.1 304 Not Modified\r\nETag: x\r\nContent-Type: a/b\r\n\
        Content-Length: 5\r\n\r\n";
    test.set_reply(&[reply], false);
    let response = test.send(get("/"));
    assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
    let names: Vec<_> = response.headers().keys().map(HeaderName::as_str).collect();
    assert_eq!(names, ["etag"]);
}

#[test]
fn protocols_are_not_switched() {
    let test = TestProxy::start("", new_zk_proxy);
    let reply = "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: a\r\n\r\n";
    test.set_reply(&[reply], false);
    let mut request = get("/");
    let headers = request.headers_mut();
    headers.insert("connection", HeaderValue::from_static("Upgrade"));
    headers.insert("upgrade", HeaderValue::from_static("a"));
    assert_eq!(test.send(request).status(), StatusCode::BAD_GATEWAY);
    let received = test.upstream.received();
    assert_eq!(received[0].header("connection"), "Upgrade");
    assert_eq!(received[0].header("upgrade"), "a");
}

#[test]
fn interim_answers_are_skipped() {
    let test = TestProxy::start("", new_zk_proxy);
    let early = "HTTP/1.1 103 Early Hints\r\nLink: a\r\n\r\n";
    test.set_reply(&[&format!("{early}{OK}")], false);
    let response = test.send(get("/"));
    assert_eq!(response.status(), StatusCode::OK);
    assert!(!response.headers().contains_key("link"));
    assert_eq!(body_of(response).unwrap(), "ok");
}

/// Clients that see the length notice the cut, the others get what there is, like from Go.
#[test]
fn an_answer_that_is_cut_off_is_only_an_error_if_it_has_a_length() {
    let test = TestProxy::start("", new_zk_proxy);
    test.set_reply(&["HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nok"], true);
    assert!(body_of(test.send(get("/"))).is_err());

    let chunked = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n";
    test.set_reply(&[chunked], true);
    assert_eq!(body_of(test.send(get("/"))).unwrap(), "ok");
}

#[test]
fn only_waiting_for_the_head_of_an_answer_times_out() {
    let test = TestProxy::start("", new_zk_proxy);
    test.set_reply(&["", OK], false);
    let response = test.send(post("a"));
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);

    let (head, body) = OK.split_at(OK.len() - 1);
    test.set_reply(&[head, body], false);
    assert_eq!(body_of(test.send(post("a"))).unwrap(), "ok");

    // The time for sending the request does not count.
    test.set_reply(&[OK], false);
    let slow = tokio_stream::iter(["a", "b", "c"]);
    let slow = tokio_stream::StreamExt::then(slow, async |part| {
        tokio::time::sleep(Duration::from_millis(500)).await;
        Ok::<_, std::io::Error>(part)
    });
    let response = test.send(post(Body::from_stream(slow)));
    assert_eq!(response.status(), StatusCode::OK);
}

#[test]
fn the_time_for_connecting_does_not_count() {
    let mut test = TestProxy::start("", new_zk_proxy);
    block_on(async {
        let socket = TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        // One connection that nobody accepts, and the next one has to wait.
        let listener = socket.listen(0).unwrap();
        let address = listener.local_addr().unwrap();
        let _first = TcpStream::connect(address).await.unwrap();
        ZK_PREFIX.set(format!("http://{address}"));
        test.proxy = new_zk_proxy();

        let server = async {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let (_first, _) = listener.accept().await.unwrap();
            let (mut stream, _) = listener.accept().await.unwrap();
            // An answer before the request would be an error.
            stream.read_u8().await.unwrap();
            stream.write_all(OK.as_bytes()).await.unwrap();
            stream
        };
        let both = async { tokio::join!(test.proxy.handle(get("/"), PEER, None), server) };
        let both = tokio::time::timeout(Duration::from_secs(10), both).await;
        let (response, _stream) = both.expect("the proxy gave up before it was connected");
        assert_eq!(response.status(), StatusCode::OK);
    });
}

#[test]
fn a_head_request_does_not_ask_for_gzip() {
    let test = TestProxy::start("", new_zk_proxy);
    let request = Request::head("/").body(Body::empty()).unwrap();
    assert_eq!(test.upstream_gets(request).header("accept-encoding"), "");
    assert_eq!(
        test.upstream_gets(get("/")).header("accept-encoding"),
        "gzip"
    );
}

#[test]
fn without_a_timeout_it_waits() {
    let mut test = TestProxy::start("", new_zk_proxy);
    ZK_RESPONSE_HEADER_TIMEOUT_TS.set(0);
    test.proxy = new_zk_proxy();
    test.set_reply(&["", OK], false);
    assert_eq!(test.send(get("/")).status(), StatusCode::OK);
}

#[test]
fn only_a_get_without_a_body_is_sent_again() {
    let test = TestProxy::start("", new_zk_proxy);
    test.set_reply(&[""], true);
    for (request, attempts) in [
        (get("/"), 3),
        (post(""), 1),
        (Request::get("/").body(Body::from("a")).unwrap(), 1),
    ] {
        assert_eq!(test.send(request).status(), StatusCode::BAD_GATEWAY);
        assert_eq!(test.upstream.received().len(), attempts);
    }
}

#[test]
#[should_panic(expected = "the target of the proxy is no URL")]
fn a_prefix_that_is_no_url_is_a_panic() {
    let test = TestProxy::start("", new_zk_proxy);
    ZK_PREFIX.set("http://upstream.test/%zz".to_string());
    let proxy = new_zk_proxy();
    block_on(proxy.handle(get("/"), PEER, None));
    drop(test);
}

async fn new_user() {
    let users = mongo_database().await.collection::<Document>("user");
    users.delete_many(doc! {}).await.unwrap();
    users.insert_one(doc! { "user_id": "SYSOP" }).await.unwrap();
}

async fn is_over18() -> bool {
    let users = mongo_database().await.collection::<Document>("user");
    let user = users.find_one(doc! {}).await.unwrap().unwrap();
    let is_set = |name: &str| user.get_bool(name).unwrap_or_default();
    assert_eq!(is_set("is_government_id"), is_set("over18"));
    is_set("over18")
}

#[test]
fn a_verification_is_stored_for_the_user() {
    let test = TestProxy::start("", new_zk_link_verify_proxy);
    let verified = r#"{"verified":true}"#;
    for (status, body, user_id, status_code, is_stored) in [
        ("200 OK", verified, Some("SYSOP"), 200, true),
        ("200 OK", verified, None, 200, false),
        ("200 OK", verified, Some("nobody"), 200, false),
        ("200 OK", r#"{"verified":false}"#, Some("SYSOP"), 200, false),
        ("200 OK", r#"{"verified":true"#, Some("SYSOP"), 502, false),
        ("201 Created", verified, Some("SYSOP"), 201, false),
        ("400 Bad Request", "text", Some("SYSOP"), 400, false),
    ] {
        block_on(new_user());
        let length = body.len();
        let reply = format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\n\r\n{body}");
        test.set_reply(&[&reply], false);
        let handled = test.proxy.handle(post("x"), PEER, user_id.map(Into::into));
        let response = block_on(handled);
        assert_eq!(response.status(), status_code, "{status} {body}");
        let expected = if status_code == 502 { "" } else { body };
        assert_eq!(body_of(response).unwrap(), expected);
        assert_eq!(block_on(is_over18()), is_stored, "{status} {body}");
    }
}

#[test]
#[should_panic(expected = "the ZK verifier answered null")]
fn a_verification_that_is_null_is_a_panic() {
    let test = TestProxy::start("", new_zk_link_verify_proxy);
    let reply = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nnull";
    test.set_reply(&[reply], false);
    test.send(post("x"));
}

/// The verifier has used up the challenge, so the user could not do it again.
#[test]
fn a_verification_is_stored_even_if_the_client_goes_away() {
    let test = TestProxy::start("", new_zk_link_verify_proxy);
    block_on(async {
        new_user().await;
        let response = Response::new(Body::from(r#"{"verified":true}"#));
        // The body is there, so this ends while the user is being stored.
        poll_once_and_drop(test.proxy.modify_response(response, Some("SYSOP".into()))).await;
        wait_until(is_over18).await;
    });
}
