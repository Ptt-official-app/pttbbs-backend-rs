//! The same bytes to the Go and the Rust proxy, in front of the same upstream.

use std::io::Write as _;
use std::net::SocketAddr;

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request};
use axum::http::StatusCode;
use mongodb::bson::{Document, doc};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tower_http::catch_panic::CatchPanicLayer;

use super::{ZkProxy, new_zk_link_verify_proxy, new_zk_proxy};
use crate::testutil::go_server::{GoServer, ZK_TIMEOUT_SECONDS};
use crate::testutil::raw_http::{Message, RawUpstream, Reply, send};
use crate::testutil::{block_on, mongo_database};
use crate::types::{ZK_PREFIX, ZK_RESPONSE_HEADER_TIMEOUT_TS};

/// One request, and what the upstream answers.
struct Exchange {
    name: String,
    request: Vec<Vec<u8>>,
    reply: Reply,
}

pub(super) const OK: &str =
    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\nok";

fn exchange(name: &str, request: impl AsRef<[u8]>, reply: impl AsRef<[u8]>) -> Exchange {
    Exchange {
        name: name.to_string(),
        request: vec![request.as_ref().to_vec()],
        reply: Reply {
            parts: vec![with_content_type(reply.as_ref())],
            ..Reply::default()
        },
    }
}

/// Go guesses the type if there is none.
fn with_content_type(reply: &[u8]) -> Vec<u8> {
    let has_type = String::from_utf8_lossy(reply).contains("Content-Type");
    let end = reply.windows(2).position(|bytes| bytes == b"\r\n");
    match end {
        Some(end) if !has_type => {
            let (start, rest) = reply.split_at(end);
            [start, b"\r\nContent-Type: a/b", rest].concat()
        }
        _ => reply.to_vec(),
    }
}

fn closing(name: &str, request: impl AsRef<[u8]>, reply: impl AsRef<[u8]>) -> Exchange {
    let mut exchange = exchange(name, request, reply);
    exchange.reply.closes = true;
    exchange
}

fn get(headers: &str) -> String {
    format!("GET /a?b=c HTTP/1.1\r\nHost: client.test\r\n{headers}\r\n")
}

fn post(headers: &str, body: &str) -> String {
    let length = body.len();
    format!(
        "POST /a HTTP/1.1\r\nHost: client.test\r\nContent-Length: {length}\r\n{headers}\r\n{body}"
    )
}

fn gzip(text: &str) -> Vec<u8> {
    let mut gzip = std::process::Command::new("gzip")
        .arg("-cn")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    gzip.stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    gzip.wait_with_output().unwrap().stdout
}

fn requests() -> Vec<Exchange> {
    let mut exchanges = Vec::new();
    for path in [
        "/",
        "/v1/zk/challenge/a%2Fb",
        "/a//b/",
        "/%7Ea%c3%a9",
        "/a+b;c=d,e",
        "/%E4%B8%AD?x=%E4%B8%AD",
        "/a|b\"{c}",
        "/a'b(c)*!$&=:@",
        "/a[b]^\\",
        "/?",
        "/?a=1&b=2&a=3",
        "/?a=1;b=2",
        "/?a=%zz&b=2",
        "/?b=2;c&a=1&d=%zz&e=+%20",
        "/?a=()*,",
        "/?a=|[]^\\{}",
        "/?a=b?c/d",
        "/a?b=%2f%2F&c",
        "/a?&&",
        "/a?=",
    ] {
        for host in ["client.test", "client.test:8080"] {
            let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");
            exchanges.push(exchange(&format!("path {path}"), request, OK));
        }
    }
    for params in [10_000, 10_001] {
        let query = vec!["a=1"; params].join("&");
        let request = format!("GET /?{query} HTTP/1.1\r\nHost: client.test\r\n\r\n");
        exchanges.push(exchange("many parameters", request, OK));
    }
    for authority in ["other.test", "user:secret@other.test:8080"] {
        let request = format!("GET http://{authority}/a?b=c HTTP/1.1\r\nHost: client.test\r\n\r\n");
        exchanges.push(exchange("an absolute URL", request, OK));
    }

    for headers in [
        "",
        "Host-Not: x\r\nX-A: 1\r\nX-B: 2\r\nx-a: 3\r\nX-A:\r\n",
        "Authorization: Bearer x\r\nCookie: a=b\r\nCookie: c=d\r\nX-CSRFToken: x\r\nx-csrftoken: y\r\n",
        "X-Forwarded-For: 10.0.0.1, 10.0.0.2\r\nX-Forwarded-Host: evil.test\r\nX-Forwarded-Proto: https\r\nForwarded: for=10.0.0.1\r\nX-Real-IP: 10.0.0.1\r\n",
        "Connection: X-A, close, authorization\r\nX-A: 1\r\nX-B: 2\r\n",
        "Connection: X-A\r\nConnection: X-B,\r\nX-A: 1\r\nX-B: 2\r\n",
        "Connection: X-Forwarded-For\r\nX-Forwarded-For: 10.0.0.1\r\n",
        "Connection: keep-alive\r\nKeep-Alive: timeout=5\r\nProxy-Connection: keep-alive\r\nProxy-Authenticate: a\r\nProxy-Authorization: b\r\nTrailer: X-T\r\nTE: gzip\r\n",
        "TE: trailers\r\n",
        "TE: gzip, Trailers\r\n",
        "TE: trailers;q=1\r\n",
        "Connection: upgrade\r\nUpgrade: websocket\r\n",
        "Connection: x, Upgrade\r\nUpgrade: a\r\nUpgrade: b\r\n",
        "Connection: upgrade\r\n",
        "Upgrade: websocket\r\n",
        "Connection: upgrade\r\nUpgrade: caf\u{e9}\r\n",
        "User-Agent: test/1\r\n",
        "User-Agent:\r\n",
        "User-Agent: a\r\nUser-Agent: b\r\n",
        "Accept: text/html\r\nAccept: b\r\n",
        "Accept-Encoding: gzip\r\n",
        "Accept-Encoding: br, zstd\r\n",
        "Accept-Encoding: identity\r\n",
        "Accept-Encoding:\r\n",
        "Accept-Encoding:\r\nAccept-Encoding: br\r\n",
        "Range: bytes=0-1\r\n",
        "X-Text: \u{4e2d}\u{6587}\r\n",
        "Origin: https://a.test\r\nReferer: https://a.test/\r\nIf-None-Match: \"a\"\r\n",
        "Expect: 100-continue\r\n",
    ] {
        exchanges.push(exchange(&format!("get {headers}"), get(headers), OK));
        let request = post(headers, "a=b");
        exchanges.push(exchange(&format!("post {headers}"), request, OK));
        // The answer is unpacked only for a client that does not ask for a compression.
        let packed = gzip("packed");
        let length = packed.len();
        let mut reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: a/b\r\nContent-Encoding: gzip\r\nETag: x\r\nContent-Length: {length}\r\n\r\n"
        )
        .into_bytes();
        reply.extend(&packed);
        exchanges.push(exchange(&format!("gzip {headers}"), get(headers), reply));
    }

    for method in [
        "GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "PURGE", "get",
    ] {
        let head = format!("{method} /a HTTP/1.1\r\nHost: client.test\r\n");
        let reply = match method {
            "HEAD" => "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n",
            _ => OK,
        };
        for (name, rest) in [
            ("no body", "\r\n"),
            ("an empty body", "Content-Length: 0\r\n\r\n"),
            ("a body", "Content-Length: 3\r\n\r\nabc"),
            (
                "chunks",
                "Transfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n",
            ),
            ("no chunks", "Transfer-Encoding: chunked\r\n\r\n0\r\n\r\n"),
        ] {
            let name = format!("{method} with {name}");
            exchanges.push(exchange(&name, format!("{head}{rest}"), reply));
        }
    }
    let large = "0123456789abcdef".repeat(200_000);
    let mut reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: a/b\r\nContent-Length: {}\r\n\r\n",
        large.len()
    );
    reply.push_str(&large);
    exchanges.push(exchange("large bodies", post("", &large), reply));
    let chunked = format!(
        "Transfer-Encoding: chunked\r\n\r\n{:x}\r\n{large}\r\n0\r\n\r\n",
        large.len()
    );
    exchanges.push(exchange(
        "large chunks",
        format!("POST /a HTTP/1.1\r\nHost: client.test\r\n{chunked}"),
        format!("HTTP/1.1 200 OK\r\nContent-Type: a/b\r\n{chunked}"),
    ));
    exchanges
}

fn replies() -> Vec<Exchange> {
    let mut exchanges = Vec::new();
    for head in [
        "200 OK\r\nX-A: 1\r\nX-B: 2\r\nx-a: 3\r\nX-A:\r\n",
        "200 OK\r\nSet-Cookie: a=b\r\nSet-Cookie: c=d\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET\r\nAccess-Control-Allow-Headers: x\r\nAccess-Control-Allow-Credentials: true\r\nAccess-Control-Expose-Headers: x\r\nAccess-Control-Max-Age: 1\r\nVary: Origin\r\n",
        "200 OK\r\nConnection: X-A, keep-alive\r\nX-A: 1\r\nKeep-Alive: timeout=5\r\nProxy-Authenticate: a\r\nProxy-Connection: b\r\nTE: c\r\nUpgrade: d\r\n",
        "200 OK\r\nDate: Mon, 01 Jan 2001 00:00:00 GMT\r\nServer: upstream\r\nLast-Modified: x\r\n",
        "200 OK\r\nContent-Type: application/json\r\nContent-Type: text/plain\r\n",
        "200 OK\r\nContent-Encoding: br\r\n",
        "200 Not The Usual Reason\r\n",
        "200\r\n",
        "201 Created\r\nLocation: /b\r\n",
        "206 Partial Content\r\nContent-Range: bytes 0-1/9\r\n",
        "301 Moved Permanently\r\nLocation: /b\r\n",
        "302 Found\r\nLocation: http://other.test/b\r\n",
        "307 Temporary Redirect\r\nLocation: /b\r\n",
        "400 Bad Request\r\n",
        "401 Unauthorized\r\nWWW-Authenticate: Basic\r\n",
        "404 Not Found\r\n",
        "418 I'm a teapot\r\n",
        "500 Internal Server Error\r\n",
        "503 Service Unavailable\r\nRetry-After: 5\r\n",
    ] {
        let reply = format!("HTTP/1.1 {head}Content-Length: 2\r\n\r\nok");
        for request in [get(""), post("", "a=b")] {
            exchanges.push(exchange(&format!("reply {head}"), request, &reply));
        }
    }
    for (name, reply) in [
        ("nothing", "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n"),
        ("204", "HTTP/1.1 204 No Content\r\nX-A: 1\r\n\r\n"),
        (
            "204 with a length",
            "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n",
        ),
        ("304", "HTTP/1.1 304 Not Modified\r\nETag: x\r\n\r\n"),
        (
            "304 with a length",
            "HTTP/1.1 304 Not Modified\r\nContent-Length: 5\r\n\r\n",
        ),
        (
            "chunks",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n",
        ),
        (
            "no chunks",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
        ),
    ] {
        exchanges.push(exchange(&format!("reply {name}"), get(""), reply));
    }
    for (name, reply) in [
        ("without a length", "HTTP/1.1 200 OK\r\n\r\nok"),
        ("nothing without a length", "HTTP/1.1 200 OK\r\n\r\n"),
        ("HTTP/1.0", "HTTP/1.0 200 OK\r\n\r\nok"),
        (
            "Connection: close",
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nok",
        ),
        ("something else", "SSH-2.0-OpenSSH\r\n\r\n"),
        ("a bad status", "HTTP/1.1 abc OK\r\n\r\n"),
        (
            "a bad length",
            "HTTP/1.1 200 OK\r\nContent-Length: x\r\n\r\n",
        ),
        (
            "a cut body",
            "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nok",
        ),
        (
            "cut chunks",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n",
        ),
        (
            "a cut chunk",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9\r\nok",
        ),
        (
            "bad chunks",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\nzz\r\n",
        ),
        (
            "a bad gzip",
            "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 2\r\n\r\nok",
        ),
        (
            "too many answers",
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nokHTTP/1.1 200 OK\r\n",
        ),
    ] {
        for request in [get(""), post("", "a=b"), get("Accept-Encoding: gzip\r\n")] {
            exchanges.push(closing(&format!("closing {name}"), request, reply));
        }
    }

    // The Rust version sends a GET again, see docs/differences.md.
    for (name, reply) in [("no answer", ""), ("half a head", "HTTP/1.1 200 OK\r\nX-A")] {
        exchanges.push(closing(&format!("closing {name}"), post("", "a=b"), reply));
    }
    exchanges
}

/// What the link-verify proxy reads and stores. The other one passes it on.
fn verifications() -> Vec<Exchange> {
    let mut exchanges = Vec::new();
    for body in [
        r#"{"verified":true,"nullifier":"n","app_id":null,"challenge":{"match":true}}"#,
        r#"{"verified":false,"reason":"no"}"#,
        r#"{"VERIFIED":true}"#,
        r#"{"verified":1}"#,
        r#"{"verified":true,"smt_root":{"trusted_at":"x"}}"#,
        r#"{"verified":true,"smt_root":{"trusted_at":"2025-01-01T00:00:00Z","match":true}}"#,
        r#"{"verified":true} x"#,
        r#"{"verified":true"#,
        "{}",
        "[]",
        "null",
        "",
        "text",
    ] {
        let length = body.len();
        for user in ["?rust_user=SYSOP", "?rust_user=nobody", "?rust_user=", ""] {
            for status in ["200 OK", "201 Created", "400 Bad Request"] {
                let request = format!(
                    "POST /link-verify{user} HTTP/1.1\r\nHost: client.test\r\nContent-Length: 1\r\n\r\nx"
                );
                let reply = format!(
                    "HTTP/1.1 {status}\r\nSet-Cookie: a=b\r\nContent-Length: {length}\r\n\r\n{body}"
                );
                let name = format!("{status} {user} {body}");
                exchanges.push(exchange(&name, request, reply));
            }
        }
    }
    let request = "POST /link-verify?rust_user=SYSOP HTTP/1.1\r\nHost: client.test\r\nContent-Length: 1\r\n\r\nx";
    let body = r#"{"verified":true}"#;
    let mut packed =
        "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nTransfer-Encoding: chunked\r\n\r\n"
            .to_string()
            .into_bytes();
    let gzipped = gzip(body);
    packed.extend(format!("{:x}\r\n", gzipped.len()).bytes());
    packed.extend(gzipped);
    packed.extend(b"\r\n0\r\n\r\n");
    exchanges.push(exchange("a packed verification", request, packed));
    exchanges.push(exchange(
        "a verification in chunks",
        request,
        format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n11\r\n{body}\r\n0\r\n\r\n"),
    ));
    exchanges.push(closing(
        "a verification without a length",
        request,
        format!("HTTP/1.1 200 OK\r\n\r\n{body}"),
    ));
    exchanges.push(closing(
        "a cut verification",
        request,
        format!("HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\n{body}"),
    ));
    exchanges.push(closing(
        "a verification in cut chunks",
        request,
        format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n11\r\n{body}\r\n"),
    ));
    exchanges
}

/// `tools/oidcop/serve_test.go` serves the Go version in the same way.
pub(super) struct RustServer {
    pub(super) address: String,
    server: JoinHandle<()>,
}

impl RustServer {
    fn start(proxy: ZkProxy) -> Self {
        let proxy = std::sync::Arc::new(proxy);
        let router = Router::new()
            .fallback(
                async move |ConnectInfo(peer): ConnectInfo<SocketAddr>, request: Request<Body>| {
                    let (query, _) = crate::gocompat::binding::parse_query(
                        request.uri().query().unwrap_or_default().as_bytes(),
                    );
                    let user_id = query
                        .get("rust_user")
                        .map(|values| values[0].as_str().into());
                    proxy.handle(request, peer.ip(), user_id).await
                },
            )
            .layer(CatchPanicLayer::custom(|_| {
                let mut response = axum::http::Response::new(Body::empty());
                *response.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
                response
            }));
        let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let service = router.into_make_service_with_connect_info::<SocketAddr>();
        let server =
            crate::testutil::spawn(async move { axum::serve(listener, service).await.unwrap() });
        RustServer { address, server }
    }
}

impl Drop for RustServer {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// Puts the config back.
struct ConfigGuard;

impl Drop for ConfigGuard {
    fn drop(&mut self) {
        ZK_PREFIX.reset();
        ZK_RESPONSE_HEADER_TIMEOUT_TS.reset();
    }
}

pub(super) struct Versions {
    pub(super) go: GoServer,
    pub(super) zk: RustServer,
    pub(super) zk_link_verify: RustServer,
    pub(super) upstream: RawUpstream,
    _config: ConfigGuard,
    _state: crate::oidcop::testinit::PackageTestState,
}

impl Versions {
    /// `prefix` with the address of the upstream in place of `{}`.
    pub(super) fn start(prefix: &str) -> Self {
        let state = crate::oidcop::testinit::setup_test();
        block_on(store_new_user());
        let config = ConfigGuard;
        let upstream = RawUpstream::start();
        let prefix = prefix.replace("{}", &upstream.address);
        ZK_PREFIX.set(prefix.clone());
        ZK_RESPONSE_HEADER_TIMEOUT_TS.set(ZK_TIMEOUT_SECONDS);
        Versions {
            go: GoServer::start(&prefix),
            zk: RustServer::start(new_zk_proxy()),
            zk_link_verify: RustServer::start(new_zk_link_verify_proxy()),
            upstream,
            _config: config,
            _state: state,
        }
    }

    fn compare(&self, exchanges: &[Exchange]) {
        let mut differences = Vec::new();
        for exchange in exchanges {
            for (go, rust) in [
                (&self.go.zk, &self.zk),
                (&self.go.zk_link_verify, &self.zk_link_verify),
            ] {
                let expected = self.record(go, exchange);
                let actual = self.record(&rust.address, exchange);
                if actual != expected {
                    let name = &exchange.name;
                    differences.push(format!("== {name}\nGo {expected}\nRust {actual}"));
                }
            }
        }
        let count = differences.len();
        assert!(count == 0, "{count}\n{}", differences.join("\n\n"));
    }

    /// What the upstream and the client get, and what is stored about the user.
    fn record(&self, address: &str, exchange: &Exchange) -> String {
        self.upstream.set_reply(exchange.reply.clone());
        let reply = String::from_utf8_lossy(&exchange.reply.parts.concat()).to_lowercase();
        let has_length = reply.contains("content-length:");
        block_on(async {
            let request: Vec<&[u8]> = exchange.request.iter().map(Vec::as_slice).collect();
            let method = String::from_utf8_lossy(request[0]);
            let method = method.split(' ').next().unwrap();
            let response = send(address, method, &request).await;

            let mut lines = Vec::new();
            for mut request in self.upstream.received() {
                // reqwest adds it, see docs/differences.md.
                request
                    .headers
                    .retain(|(name, value)| !(name == "accept" && value == "*/*"));
                lines.push(format!("upstream {}", text(&request)));
            }
            let mut response = response.unwrap_or_default();
            // Those of the servers.
            let year = "2001";
            response
                .headers
                .retain(|(name, value)| name != "date" || value.contains(year));
            if method == "HEAD" {
                let empty = ("content-length".to_string(), "0".to_string());
                response.headers.retain(|header| *header != empty);
            }
            let framing = [("content-length", "0"), ("transfer-encoding", "chunked")];
            if !has_length && response.body.is_empty() {
                // Go sends either one, depending on how fast the upstream ends the body.
                for (name, value) in &mut response.headers {
                    if framing.contains(&(name.as_str(), value.as_str())) {
                        (*name, *value) = ("length".into(), "none".into());
                    }
                }
                // They are in the order of the names, and one of them has another name now.
                response.headers.sort_by(|a, b| a.0.cmp(&b.0));
            }
            lines.push(format!("client {}", text(&response)));
            let users = mongo_database().await.collection::<Document>("user");
            let mut stored = users.find(doc! {}).await.unwrap();
            assert!(stored.advance().await.unwrap());
            let mut user = stored.deserialize_current().unwrap();
            assert!(!stored.advance().await.unwrap());
            if user != new_user() {
                store_new_user().await;
            }
            if let Some(time) = user.get_mut("is_government_id_ns") {
                let now = crate::types::now_nano_ts().0;
                assert!((now - time.as_i64().unwrap()).abs() < 5_000_000_000);
                *time = "now".into();
            }
            lines.push(format!("user {user}"));
            lines.join("\n")
        })
    }
}

fn new_user() -> Document {
    doc! { "_id": 1, "user_id": "SYSOP" }
}

async fn store_new_user() {
    let users = mongo_database().await.collection::<Document>("user");
    users.delete_many(doc! {}).await.unwrap();
    users.insert_one(new_user()).await.unwrap();
}

pub(super) fn text(message: &Message) -> String {
    let headers = message.headers.iter();
    let headers: Vec<String> = headers
        .map(|(name, value)| format!("{name}: {value}"))
        .collect();
    let mut body = String::from_utf8_lossy(&message.body).into_owned();
    if body.len() > 1000 {
        let sum = message.body.iter().fold(0u32, |sum, b| {
            sum.wrapping_mul(31).wrapping_add((*b).into())
        });
        body = format!("{} bytes, {sum}", body.len());
    }
    let cut = if message.is_cut { " (cut)" } else { "" };
    let mut start = message.start.clone();
    if start.len() > 1000 {
        start = format!("{}...{}", &start[..50], start.len());
    }
    format!("{start} [{}] {body:?}{cut}", headers.join(", "))
}

#[test]
fn the_proxy_is_like_go() {
    let versions = Versions::start("http://{}");
    versions.compare(&requests());
    versions.compare(&replies());
    versions.compare(&verifications());
}

#[test]
fn the_prefix_is_used_like_go() {
    for prefix in [
        "http://{}/base/?z=1&a=2",
        "http://{}/base%2F/x",
        "http://{}/?",
    ] {
        Versions::start(prefix).compare(&requests()[..50]);
    }
}

#[test]
fn an_upstream_that_does_not_answer_is_like_go() {
    for prefix in [
        "http://127.0.0.1:1",
        "",
        "/path",
        "ftp://{}",
        "https://{}",
        "http://{}/%zz",
        "http://user:pass@{}",
        "http://{}/a b",
    ] {
        let versions = Versions::start(prefix);
        let requests = [get(""), post("", "a=b")];
        let exchanges: Vec<_> = requests.iter().map(|r| exchange(prefix, r, OK)).collect();
        versions.compare(&exchanges);
    }
}
