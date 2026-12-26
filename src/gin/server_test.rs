use std::net::{SocketAddr, TcpListener as StdListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::http::HeaderMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, timeout};

use super::server::{Timeouts, listen, serve, split_host_port};
use super::{Engine, Router, TrustedProxies};
use crate::testutil::{block_on, serial, spawn, wait_until};

/// The address that `listen` has chosen, or its error.
fn listen_on(address: &str) -> Result<(tokio::net::TcpListener, SocketAddr), String> {
    let listener = block_on(listen(address)).map_err(|e| e.to_string())?;
    let address = listener.local_addr().unwrap();
    Ok((listener, address))
}

fn connects(address: &str, port: u16) -> bool {
    TcpStream::connect((address, port)).is_ok()
}

#[test]
fn an_address_without_a_host_is_for_ipv4_and_ipv6() {
    for address in [":0", "[::]:0", "0.0.0.0:0", ":"] {
        let (_listener, local) = listen_on(address).unwrap();
        assert!(connects("127.0.0.1", local.port()), "{address}");
        assert!(connects("::1", local.port()), "{address}");
    }
}

#[test]
fn an_address_with_a_host_is_only_for_that_host() {
    for (address, host, other) in [
        ("127.0.0.1:0", "127.0.0.1", "::1"),
        ("localhost:0", "127.0.0.1", "::1"),
        ("[::1]:0", "::1", "127.0.0.1"),
    ] {
        let (_listener, local) = listen_on(address).unwrap();
        assert!(connects(host, local.port()), "{address}");
        assert!(!connects(other, local.port()), "{address}");
    }
}

#[test]
fn an_address_in_use_is_an_error() {
    let ipv4 = StdListener::bind("127.0.0.1:0").unwrap();
    let port = ipv4.local_addr().unwrap().port();
    for (address, dialed) in [
        (format!("127.0.0.1:{port}"), format!("127.0.0.1:{port}")),
        (format!("localhost:{port}"), format!("127.0.0.1:{port}")),
        (format!(":{port}"), format!(":{port}")),
    ] {
        let error = format!("listen tcp {dialed}: bind: address already in use");
        assert_eq!(listen_on(&address).map(|_| ()), Err(error));
    }
}

#[test]
fn a_malformed_address_is_the_error_of_go() {
    for (address, error) in [
        ("localhost", "address localhost: missing port in address"),
        ("[::1]", "address [::1]: missing port in address"),
        ("::1:80", "address ::1:80: too many colons in address"),
        ("[::1:80", "address [::1:80: missing ']' in address"),
        ("localhost:x", "lookup tcp/x: unknown port"),
        (":99999", "address 99999: invalid port"),
        ("localhost:-1", "address -1: invalid port"),
    ] {
        let error = format!("listen tcp: {error}");
        assert_eq!(listen_on(address).map(|_| ()), Err(error));
    }
}

#[test]
fn a_host_and_a_port_are_split_like_in_go() {
    for (address, expected) in [
        (":3457", ("", 3457)),
        ("localhost:3457", ("localhost", 3457)),
        ("[::]:3457", ("::", 3457)),
        ("0.0.0.0:3457", ("0.0.0.0", 3457)),
        ("localhost:", ("localhost", 0)),
    ] {
        assert_eq!(split_host_port(address), Ok(expected), "{address}");
    }
}

/// How long anything but a limit of the server may take on a busy machine.
const PATIENCE: Duration = Duration::from_secs(20);

/// A server whose requests wait until `is_released`.
struct Holding {
    address: SocketAddr,
    begun: Arc<AtomicUsize>,
    /// Counts the lines of the access log, which come after everything else.
    done: Arc<AtomicUsize>,
    is_released: watch::Sender<bool>,
    running: watch::Sender<bool>,
    served: JoinHandle<()>,
}

impl Holding {
    async fn start(shutdown: Duration) -> Self {
        let (begun, done) = <(Arc<AtomicUsize>, Arc<AtomicUsize>)>::default();
        let is_released = watch::Sender::new(false);
        let mut engine = Engine::new(TrustedProxies::default(), HeaderMap::new());
        engine.log_to({
            let done = done.clone();
            Box::new(move |_| {
                done.fetch_add(1, Ordering::SeqCst);
            })
        });
        engine.get("/", {
            let begun = begun.clone();
            let mut is_released = is_released.subscribe();
            async move || {
                begun.fetch_add(1, Ordering::SeqCst);
                let _ = is_released.wait_for(|is_released| *is_released).await;
            }
        });
        let listener = listen("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let timeouts = Timeouts {
            read: PATIENCE,
            shutdown,
        };
        let (running, is_told) = watch::channel(false);
        let served = tokio::spawn(serve(listener, Router::from(engine), timeouts, is_told));
        Holding {
            address,
            begun,
            done,
            is_released,
            running,
            served,
        }
    }

    /// Returns when all of the requests have begun.
    async fn request(&self, n_clients: usize) -> Vec<tokio::net::TcpStream> {
        let n_begun = self.begun.load(Ordering::SeqCst) + n_clients;
        let mut clients = Vec::new();
        for _ in 0..n_clients {
            let mut client = tokio::net::TcpStream::connect(self.address).await.unwrap();
            let request = b"GET / HTTP/1.1\r\nHost: a\r\n\r\n";
            client.write_all(request).await.unwrap();
            clients.push(client);
        }
        wait_until(async || self.begun.load(Ordering::SeqCst) == n_begun).await;
        clients
    }
}

fn reset(clients: Vec<tokio::net::TcpStream>) {
    for client in clients {
        client.set_zero_linger().unwrap();
    }
}

#[test]
fn requests_of_clients_that_are_gone_end_before_the_server_does() {
    const N_CLIENTS: usize = 100;
    // The metrics count the requests of every engine.
    let _serial = serial();
    block_on(async {
        let mut server = Holding::start(PATIENCE).await;
        reset(server.request(N_CLIENTS).await);
        server.running.send_replace(true);
        let early = timeout(Duration::from_millis(500), &mut server.served).await;
        assert!(early.is_err(), "the server has not waited");

        server.is_released.send_replace(true);
        timeout(PATIENCE, server.served).await.unwrap().unwrap();
        assert_eq!(server.done.load(Ordering::SeqCst), N_CLIENTS);
    });
}

#[test]
fn all_requests_share_the_time_for_the_shutdown_and_go_on_after_it() {
    let limit = Duration::from_secs(1);
    let _serial = serial();
    block_on(async {
        let server = Holding::start(limit).await;
        let _waiting = server.request(1).await;
        reset(server.request(1).await);
        let start = Instant::now();
        server.running.send_replace(true);
        timeout(PATIENCE, server.served).await.unwrap().unwrap();
        let elapsed = start.elapsed();
        assert!((limit..limit * 9 / 5).contains(&elapsed), "{elapsed:?}");
        assert_eq!(server.done.load(Ordering::SeqCst), 0);

        server.is_released.send_replace(true);
        wait_until(async || server.done.load(Ordering::SeqCst) == 2).await;
    });
}

/// Go writes the answer to such a request without the help of its server, so it has neither a date
/// nor a length.
#[test]
fn a_request_that_no_router_sees_gets_the_same_bytes_as_in_go() {
    let refused = |first_line: &str, body: &str| {
        format!(
            "HTTP/1.1 {first_line}\r\nContent-Type: text/plain; charset=utf-8\r\n\
             Connection: close\r\n\r\n{body}"
        )
    };
    let bad_request = refused("400 Bad Request", "400 Bad Request");
    let no_host = "400 Bad Request: missing required Host header";
    let malformed_host = "400 Bad Request: malformed Host header";
    let encoding = "Unsupported transfer encoding";

    // The metrics count the requests of every engine.
    let _serial = serial();
    let (server, _running) = start_answering();
    for (request, expected) in [
        ("GET /%zz HTTP/1.1\r\nHost: a\r\n\r\n", &bad_request),
        ("HEAD /%zz HTTP/1.1\r\nHost: a\r\n\r\n", &bad_request),
        ("GET /%zz HTTP/1.0\r\n\r\n", &bad_request),
        (
            "POST /%zz HTTP/1.1\r\nHost: a\r\nContent-Length: 2\r\n\r\nab",
            &bad_request,
        ),
        ("GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n", &bad_request),
        ("GET / HTTP/1.1\r\n\r\n", &refused(no_host, no_host)),
        (
            "GET / HTTP/1.1\r\nHost: a/b\r\n\r\n",
            &refused(malformed_host, malformed_host),
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n",
            &refused("501 Not Implemented", encoding),
        ),
    ] {
        assert_eq!(&send_raw(server, request), expected, "{request:?}");
    }

    let after_another = "GET / HTTP/1.1\r\nHost: a\r\n\r\nGET /%zz HTTP/1.1\r\nHost: a\r\n\r\n";
    let answers = send_raw(server, after_another);
    let first = answers.strip_suffix(&bad_request).unwrap_or(&answers);
    assert!(first.starts_with("HTTP/1.1 200 OK\r\n"), "{answers:?}");
    assert!(first.contains("\r\ndate: "), "{answers:?}");
    assert!(first.ends_with("\r\n\r\nanswered"), "{answers:?}");
}

#[test]
fn a_head_request_gets_the_length_of_a_large_answer() {
    let _serial = serial();
    let (server, _running) = start_answering();
    let request = "HEAD /page HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n";
    let answer = send_raw(server, request);
    assert!(
        answer.contains("\r\ncontent-length: 3000\r\n"),
        "{answer:?}"
    );
    assert!(answer.ends_with("\r\n\r\n"), "{answer:?}");
}

/// It runs until the sender is dropped.
fn start_answering() -> (SocketAddr, watch::Sender<bool>) {
    let mut engine = Engine::new(TrustedProxies::default(), HeaderMap::new());
    engine.log_to(Box::new(|_| {}));
    engine.get("/", async || "answered");
    engine.no_route(async || "x".repeat(3000));
    let (listener, address) = listen_on("127.0.0.1:0").unwrap();
    let timeouts = Timeouts {
        read: PATIENCE,
        shutdown: PATIENCE,
    };
    let (running, is_told) = watch::channel(false);
    spawn(serve(listener, Router::from(engine), timeouts, is_told));
    (address, running)
}

/// All bytes until the server closes the connection.
fn send_raw(server: SocketAddr, request: &str) -> String {
    block_on(async {
        let mut stream = tokio::net::TcpStream::connect(server).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        let read = stream.read_to_string(&mut answer);
        timeout(PATIENCE, read).await.unwrap().unwrap();
        answer
    })
}
