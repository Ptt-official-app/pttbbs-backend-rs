//! What `net/http` does with requests and errors, as exported from Go 1.26.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use prometheus::TextEncoder;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::*;
use crate::gocompat::error::Result;
use crate::metrics::{METRICS, ROUTE_NONE};
use crate::pttbbs::api::GetVersionResult;
use crate::testutil::http_server::{Answer, HttpServer};
use crate::testutil::{block_on, serial, spawn};
use crate::types::EXPIRE_HTTP_REQUEST_TS;

type Answered = (isize, Result<GetVersionResult>);

/// Sends the bytes to the first client after `delay` and closes the connection.
fn start_raw_server(answer: &'static str, delay: Duration) -> (String, JoinHandle<String>) {
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let session = async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut received = Vec::new();
        while !received.ends_with(b"null") {
            assert_ne!(stream.read_buf(&mut received).await.unwrap(), 0);
        }
        tokio::time::sleep(delay).await;
        stream.write_all(answer.as_bytes()).await.unwrap();
        String::from_utf8(received).unwrap()
    };
    (url, spawn(session))
}

fn post(url: &str, headers: BTreeMap<String, String>) -> (isize, String) {
    let got: Answered = block_on(backend_post(None, url, &NO_PARAMS, headers));
    (got.0, got.1.unwrap_err().to_string())
}

fn post_to_raw_server(answer: &'static str, delay: Duration) -> (isize, String) {
    let (url, _server) = start_raw_server(answer, delay);
    let (status_code, error) = post(&format!("{url}/x"), BTreeMap::new());
    (status_code, error.replace(&url, "URL"))
}

#[test]
fn the_request_has_the_headers_of_go() {
    let _serial = serial();
    let (url, server) = start_raw_server("HTTP/1.1 200 OK\r\n\r\nx", Duration::ZERO);
    post(&format!("{url}/x"), BTreeMap::new());

    let received = block_on(server).unwrap();
    let (head, _) = received.split_once("\r\n\r\n").unwrap();
    let mut lines: Vec<&str> = head.split("\r\n").collect();
    assert_eq!(lines.remove(0), "POST /x HTTP/1.1");
    lines.sort_unstable();
    let host = format!("Host: {}", url.trim_start_matches("http://"));
    let expected = [
        "Accept-Encoding: gzip",
        // reqwest always adds this one; Go does not send it.
        "Accept: */*",
        "Content-Length: 4",
        "Content-Type: application/json",
        &host,
        "User-Agent: Go-http-client/1.1",
        "X-Forwarded-For: 127.0.0.1",
    ];
    assert_eq!(lines, expected);
}

#[test]
fn a_connection_closed_before_the_response_is_eof() {
    let _serial = serial();
    let got = post_to_raw_server("", Duration::ZERO);
    assert_eq!(got, (500, r#"Post "URL/x": EOF"#.into()));
}

#[test]
fn a_cut_body_is_a_501() {
    let _serial = serial();
    let answers = [
        "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc",
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n",
    ];
    for answer in answers {
        let got = post_to_raw_server(answer, Duration::ZERO);
        assert_eq!(got, (501, "unexpected EOF".into()), "{answer}");
    }
}

#[test]
fn the_timeout_covers_the_response_and_the_body() {
    let _serial = serial();
    EXPIRE_HTTP_REQUEST_TS.set(0);
    let late = post_to_raw_server("HTTP/1.1 200 OK\r\n\r\n{}", Duration::from_millis(300));
    EXPIRE_HTTP_REQUEST_TS.set(1);
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let url = format!("http://{}/x", listener.local_addr().unwrap());
    let server = spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        assert_ne!(stream.read(&mut [0; 1024]).await.unwrap(), 0);
        let head = b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc";
        stream.write_all(head).await.unwrap();
        // Keeps the connection open until the client gives up.
        stream.read_to_end(&mut Vec::new()).await.ok();
    });
    let stalled = post(&url, BTreeMap::new());
    EXPIRE_HTTP_REQUEST_TS.reset();
    server.abort();

    let error = r#"Post "URL/x": context deadline exceeded"#;
    assert_eq!(late, (500, error.into()));
    assert_eq!(stalled, (501, "context deadline exceeded".into()));
}

/// Answers the first `answered` requests of every connection, then closes it when another request
/// has arrived. Returns the URL and the number of requests.
fn start_dropping_server(
    answered: usize,
    drop_after: Duration,
    with_reset: bool,
) -> (String, Arc<AtomicUsize>) {
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let url = format!("http://{}/x", listener.local_addr().unwrap());
    let count = Arc::new(AtomicUsize::new(0));
    let received_count = count.clone();
    spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let count = count.clone();
            tokio::spawn(async move {
                for index in 0.. {
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") && !request.ends_with(b"null") {
                        if stream.read_buf(&mut request).await.unwrap_or(0) == 0 {
                            return;
                        }
                    }
                    count.fetch_add(1, Ordering::SeqCst);
                    if index == answered {
                        break;
                    }
                    let answer = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
                    stream.write_all(answer).await.unwrap();
                }
                tokio::time::sleep(drop_after).await;
                if with_reset {
                    stream.set_zero_linger().unwrap();
                }
            });
        }
    });
    (url, received_count)
}

fn get(url: &str) -> Answered {
    block_on(backend_get(None, url, &NO_PARAMS, BTreeMap::new()))
}

#[test]
fn a_get_is_sent_again_after_a_kept_connection_was_closed() {
    let _serial = serial();
    for with_reset in [false, true] {
        let (url, count) = start_dropping_server(1, Duration::ZERO, with_reset);
        let failed = (0..20).filter(|_| get(&url).1.is_err()).count();
        assert_eq!(failed, 0, "with_reset: {with_reset}");
        assert!(count.load(Ordering::SeqCst) > 20, "no connection was kept");
    }
}

#[test]
fn a_post_is_never_sent_again() {
    let _serial = serial();
    let (url, count) = start_dropping_server(1, Duration::ZERO, false);
    let first: Answered = block_on(backend_post(None, &url, &NO_PARAMS, BTreeMap::new()));
    assert_eq!(first.0, 200);
    let error = format!("Post \"{url}\": EOF");
    assert_eq!(post(&url, BTreeMap::new()), (500, error));
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn a_get_is_sent_at_most_three_times_and_counted_once() {
    let _serial = serial();
    for (with_reset, reason) in [(false, "EOF"), (true, "read: connection reset by peer")] {
        let (url, count) = start_dropping_server(0, Duration::ZERO, with_reset);
        let before = calls("GET", "error");
        let (status_code, result) = get(&url);
        let error = format!("Get \"{url}?\": {reason}");
        assert_eq!((status_code, result.unwrap_err().to_string()), (500, error));
        assert_eq!(count.load(Ordering::SeqCst), 3);
        assert_eq!(calls("GET", "error") - before, 1);
    }
}

#[test]
fn the_timeout_covers_all_attempts_of_a_get() {
    let _serial = serial();
    let (url, count) = start_dropping_server(0, Duration::from_millis(700), false);
    EXPIRE_HTTP_REQUEST_TS.set(1);
    let (status_code, result) = get(&url);
    EXPIRE_HTTP_REQUEST_TS.reset();
    let error = format!("Get \"{url}?\": context deadline exceeded");
    assert_eq!((status_code, result.unwrap_err().to_string()), (500, error));
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn a_get_with_an_invalid_body_is_not_sent_again() {
    let _serial = serial();
    let server = HttpServer::start(|_| Answer {
        headers: vec![("Content-Encoding", "gzip".into())],
        ..Answer::new(200, "not gzip")
    });
    assert_eq!(get(&server.url).0, 501);
    assert_eq!(server.received().len(), 1);
}

#[test]
fn an_invalid_header_value_is_an_error() {
    let _serial = serial();
    let headers = BTreeMap::from([("Authorization".to_string(), "a\nb".to_string())]);
    let error =
        r#"Post "http://127.0.0.1:1/x": net/http: invalid header field value for "Authorization""#;
    assert_eq!(post("http://127.0.0.1:1/x", headers), (500, error.into()));
}

/// Go also names the DNS server.
#[test]
fn an_unknown_host_is_an_error() {
    let _serial = serial();
    let error = r#"Post "http://nohost.invalid/x": dial tcp: lookup nohost.invalid: no such host"#;
    let got = post("http://nohost.invalid/x", BTreeMap::new());
    assert_eq!(got, (500, error.into()));
}

#[test]
fn a_route_with_dot_segments_is_never_sent() {
    let _serial = serial();
    let server = HttpServer::answering(200, "{}");
    let url = format!("{}/v1/board/../token", server.url);
    let error = format!("Post \"{url}\": unsupported path or query in URL");
    assert_eq!(post(&url, BTreeMap::new()), (500, error));
    assert!(server.received().is_empty());
}

#[test]
fn a_redirect_is_followed_at_most_ten_times() {
    let _serial = serial();
    let server = HttpServer::start(|_| Answer {
        headers: vec![("Location", "/again".into())],
        ..Answer::new(302, "")
    });
    let (status_code, error) = post(&format!("{}/first", server.url), BTreeMap::new());
    assert_eq!(status_code, 500);
    assert!(error.ends_with(": stopped after 10 redirects"), "{error}");

    let received = server.received();
    assert_eq!(received.len(), 10);
    assert_eq!(received[0].method, "POST");
    // Go turns a POST into a GET as well.
    assert_eq!(received[1].method, "GET");
}

#[test]
#[should_panic(expected = "the backend answered null")]
fn a_null_body_panics() {
    let _serial = serial();
    let server = HttpServer::answering(200, "null");
    let _: Answered = block_on(backend_get(None, &server.url, &NO_PARAMS, BTreeMap::new()));
}

#[test]
fn an_error_status_has_the_message_of_the_body() {
    let _serial = serial();
    let (url, _server) = start_raw_server("HTTP/1.1 500 X\r\n\r\n", Duration::ZERO);
    assert_eq!(post(&url, BTreeMap::new()), (500, String::new()));

    let server = HttpServer::answering(404, r#"{"msg":"lower case","Total":1}"#);
    let got = post(&server.url, BTreeMap::new());
    assert_eq!(got, (404, "lower case".into()));
    let server = HttpServer::answering(400, r#"{"Msg":1}"#);
    let got = post(&server.url, BTreeMap::new());
    assert_eq!(got, (400, r#"{"Msg":1}"#.into()));
}

fn calls(method: &str, code: &str) -> u64 {
    let labels = format!("{{code=\"{code}\",method=\"{method}\",route=\"{ROUTE_NONE}\"}} ");
    let start = format!("pttbbs_backend_gopttbbs_requests_total{labels}");
    let metrics = METRICS.registry.gather();
    let text = TextEncoder::new().encode_to_string(&metrics).unwrap();
    let value = text.lines().find_map(|line| line.strip_prefix(&start));
    value.map_or(0, |value| value.parse::<u64>().unwrap())
}

#[test]
fn a_call_is_counted_with_its_status_or_error() {
    let _serial = serial();
    let server = HttpServer::answering(418, "");
    let before = (calls("POST", "418"), calls("POST", "error"));
    post(&server.url, BTreeMap::new());
    post("http://127.0.0.1:1", BTreeMap::new());
    let after = (calls("POST", "418"), calls("POST", "error"));
    assert_eq!((after.0 - before.0, after.1 - before.1), (1, 1));
}
