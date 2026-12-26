//! Bodies that are on their way while something else happens, with the Go and the Rust proxy.

use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use super::go_proxy_test::{OK, Versions, text};
use crate::testutil::raw_http::{RawUpstream, Reply, exchange};
use crate::testutil::{block_on, wait_until};

/// More than Go collects before it sends anything.
const PART: usize = 5000;

struct Upload {
    name: &'static str,
    /// Sent with pauses.
    request: Vec<String>,
    reply: Reply,
    /// The client closes the connection when it has sent the request, without waiting for the
    /// response.
    is_aborted: bool,
}

fn head(method: &str, framing: &str) -> String {
    format!("{method} /a HTTP/1.1\r\nHost: client.test\r\n{framing}\r\n\r\n")
}

/// The head with the first part of the body, and the other parts.
fn with_length(length: usize, parts: &[usize]) -> Vec<String> {
    let mut request: Vec<String> = parts.iter().map(|size| "a".repeat(*size)).collect();
    request[0].insert_str(0, &head("POST", &format!("Content-Length: {length}")));
    request
}

fn chunked(method: &str, chunks: &[usize], end: &str) -> Vec<String> {
    let mut request: Vec<String> = chunks
        .iter()
        .map(|size| format!("{size:x}\r\n{}\r\n", "a".repeat(*size)))
        .collect();
    request[0].insert_str(0, &head(method, "Transfer-Encoding: chunked"));
    request.last_mut().unwrap().push_str(end);
    request
}

const END: &str = "0\r\n\r\n";

fn reply(text: &str) -> Reply {
    Reply {
        parts: vec![text.as_bytes().to_vec()],
        ..Reply::default()
    }
}

fn early(text: &str) -> Reply {
    Reply {
        is_early: true,
        ..reply(text)
    }
}

/// What the upstream and the client get, and whether the client can use the connection again.
/// Every target is only used once.
async fn record(upstream: &RawUpstream, address: &str, target: &str, upload: &Upload) -> String {
    upstream.set_reply_to(target, upload.reply.clone());
    let mut request = upload.request.clone();
    request[0] = request[0].replacen("/a", target, 1);
    let is_reading = || upstream.is_reading_at(target);

    let mut stream = BufReader::new(TcpStream::connect(address).await.unwrap());
    let mut lines = Vec::new();
    if upload.is_aborted {
        for part in &request {
            stream.write_all(part.as_bytes()).await.unwrap();
            wait_until(async || is_reading()).await;
        }
        drop(stream);
    } else {
        let parts: Vec<&[u8]> = request.iter().map(String::as_bytes).collect();
        let method = request[0].split(' ').next().unwrap();
        let mut responses = vec![exchange(&mut stream, method, &parts).await];
        // An early answer can be here while the upstream still reads. It would then record the next
        // request first.
        wait_until(async || !is_reading()).await;
        let next = head("GET", "Accept-Encoding: br").replacen("/a", target, 1);
        upstream.set_reply_to(target, reply(OK));
        responses.push(exchange(&mut stream, "GET", &[next.as_bytes()]).await);
        for response in responses {
            let mut response = response.unwrap_or_default();
            // Go announces that it closes the connection, see docs/differences.md. The next
            // request shows that it is closed.
            response
                .headers
                .retain(|(name, _)| !["date", "connection"].contains(&name.as_str()));
            lines.push(format!("client {}", text(&response)));
        }
    }
    wait_until(async || !is_reading()).await;
    for mut request in upstream.received_at(target) {
        request
            .headers
            .retain(|(name, value)| !(name == "accept" && value == "*/*"));
        if request.is_cut {
            // How much of it was sent before is a matter of buffers.
            request.body.clear();
        }
        lines.push(format!("upstream {}", text(&request)));
    }
    lines.join("\n").replace(target, "/a")
}

/// Runs all of them at the same time, since most of the time is spent in pauses.
fn compare(uploads: impl IntoIterator<Item = Upload>) {
    let versions = &Versions::start("http://{}");
    let pairs = [
        (&versions.go.zk, &versions.zk),
        (&versions.go.zk_link_verify, &versions.zk_link_verify),
    ];
    let uploads: Vec<Upload> = uploads.into_iter().collect();
    let differences: Vec<String> = std::thread::scope(|scope| {
        let mut running = Vec::new();
        for (i, upload) in uploads.iter().enumerate() {
            for (j, (go, rust)) in pairs.iter().enumerate() {
                let [go, rust] = [("go", *go), ("rust", &rust.address)].map(|(name, address)| {
                    let target = format!("/{name}/{i}/{j}/end");
                    let upstream = &versions.upstream;
                    scope.spawn(move || block_on(record(upstream, address, &target, upload)))
                });
                running.push((upload.name, go, rust));
            }
        }
        let results = running
            .into_iter()
            .map(|(name, go, rust)| (name, go.join().unwrap(), rust.join().unwrap()));
        results
            .filter(|(_, expected, actual)| actual != expected)
            .map(|(name, expected, actual)| format!("== {name}\nGo {expected}\nRust {actual}"))
            .collect()
    });
    let count = differences.len();
    assert!(count == 0, "{count}\n{}", differences.join("\n\n"));
}

fn upload(name: &'static str, request: Vec<String>, reply: Reply) -> Upload {
    Upload {
        name,
        request,
        reply,
        is_aborted: false,
    }
}

/// An upstream that also closes the connection is left out: both versions pass its answer on or
/// answer 502, by chance.
#[test]
fn an_answer_before_the_end_of_the_body_is_like_go() {
    /// More than hyper may still read before it closes the connection. It keeps the connection when
    /// it reaches the end.
    const LARGE: usize = 4 << 20;
    let refused = "HTTP/1.1 400 Bad Request\r\nContent-Type: a/b\r\nContent-Length: 2\r\n\r\nno";
    let chunks = "HTTP/1.1 200 OK\r\nContent-Type: a/b\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n";
    let mut expecting = with_length(2 * PART, &[PART; 2]);
    expecting[0] = expecting[0].replacen("\r\n", "\r\nExpect: 100-continue\r\n", 1);
    // The upload ends while the answer is on its way.
    let (start, end) = OK.split_at(OK.len() - 1);
    let slow = Reply {
        parts: [start, "", end].map(|part| part.as_bytes().to_vec()).into(),
        ..early("")
    };
    compare([
        upload("a length", with_length(2 * PART, &[PART; 2]), early(OK)),
        upload("Expect", expecting, early(refused)),
        upload("a slow answer", with_length(2 * PART, &[PART; 2]), slow),
        upload("chunks", chunked("POST", &[PART; 2], END), early(OK)),
        upload("refused", with_length(2 * PART, &[PART; 2]), early(refused)),
        upload(
            "answered in chunks",
            with_length(2 * PART, &[PART; 2]),
            early(chunks),
        ),
        upload(
            "204",
            with_length(2 * PART, &[PART; 2]),
            early("HTTP/1.1 204 No Content\r\n\r\n"),
        ),
        upload(
            "a large rest",
            with_length(LARGE, &[PART, LARGE - PART]),
            early(OK),
        ),
        upload(
            "a large chunk",
            chunked("POST", &[PART, LARGE], END),
            early(OK),
        ),
    ]);
}

#[test]
fn a_body_that_is_read_slowly_is_like_go() {
    /// More than the sockets hold.
    const SIZE: usize = 16 << 20;
    let late = Reply {
        reads_late: true,
        ..reply(OK)
    };
    compare([
        upload("a length", with_length(SIZE, &[SIZE]), late.clone()),
        upload("chunks", chunked("POST", &[SIZE], END), late),
    ]);
}

#[test]
fn a_client_that_goes_away_is_like_go() {
    let aborted = |name, request| Upload {
        is_aborted: true,
        ..upload(name, request, reply(OK))
    };
    compare([
        aborted("a length", with_length(3 * PART, &[PART; 2])),
        aborted("chunks", chunked("POST", &[PART; 2], "")),
        aborted("a chunk", chunked("POST", &[PART, PART], "ffff\r\naaa")),
    ]);
}

#[test]
fn a_body_that_starts_late_is_like_go() {
    let mut uploads = Vec::new();
    for method in ["GET", "DELETE", "OPTIONS", "POST"] {
        for (name, rest) in [
            ("chunks that start late", "3\r\nabc\r\n0\r\n\r\n"),
            ("no chunks", END),
        ] {
            let request = vec![head(method, "Transfer-Encoding: chunked"), rest.to_string()];
            uploads.push(upload(name, request, reply(OK)));
        }
    }
    compare(uploads);
}

/// The pauses are longer than the timeout.
#[test]
fn a_slow_client_or_upstream_is_like_go() {
    let get = || vec![head("GET", "X-A: b")];
    let post = |parts: &[usize]| with_length(parts.iter().sum(), parts);
    let slow = |parts: &[&str]| Reply {
        parts: parts.iter().map(|part| part.as_bytes().to_vec()).collect(),
        ..Reply::default()
    };
    let (start, end) = OK.split_at(OK.len() - 2);
    let (half, rest) = OK.split_at(20);
    compare([
        upload("a slow head", get(), slow(&["", OK])),
        upload("a slow head after a body", post(&[3]), slow(&["", OK])),
        upload("half a head", get(), slow(&[half, rest])),
        upload("a slow body", get(), slow(&[start, end])),
        upload("a slow request", post(&[2, 1]), slow(&[OK])),
    ]);
}
