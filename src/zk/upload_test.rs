//! `go_upload_test` compares more of this with the Go version.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes, to_bytes};
use axum::http::StatusCode;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tonic::codegen::tokio_stream::wrappers::ReceiverStream;
use tonic::codegen::tokio_stream::{self, StreamExt};

use super::new_zk_proxy;
use super::reverse_proxy_test::{OK, PEER, TestProxy, post};
use crate::testutil::raw_http::Reply;
use crate::testutil::{block_on, wait_until};
use crate::types::ZK_PREFIX;

const CHUNK: usize = 64 << 10;

/// A body in chunks that are made when they are asked for, and how many were.
fn chunks(number: usize) -> (Body, Arc<AtomicUsize>) {
    let made = Arc::new(AtomicUsize::new(0));
    let counter = made.clone();
    let chunks = tokio_stream::iter(0..number).map(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
        chunk()
    });
    (Body::from_stream(chunks), made)
}

fn reply(is_early: bool) -> Reply {
    Reply {
        parts: vec![OK.as_bytes().to_vec()],
        is_early,
        ..Reply::default()
    }
}

#[test]
fn a_large_body_is_not_collected() {
    const SIZE: usize = 64 << 20;
    /// What the sockets and hyper hold at most, with much to spare.
    const MAX_ON_THE_WAY: usize = 24 << 20;
    let mut test = TestProxy::start("", new_zk_proxy);
    block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        ZK_PREFIX.set(format!("http://{}", listener.local_addr().unwrap()));
        test.proxy = new_zk_proxy();
        let (body, made) = chunks(SIZE / CHUNK);

        let upstream = async {
            let (mut stream, _) = listener.accept().await.unwrap();
            stream.read_u8().await.unwrap();
            let mut before = 0;
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                let now = made.load(Ordering::Relaxed);
                if now == before {
                    break;
                }
                before = now;
            }
            assert!(before > 0);
            assert!(before * CHUNK < MAX_ON_THE_WAY, "{before} chunks");

            let mut received = 0;
            let mut buffer = vec![0; CHUNK];
            let mut end = Vec::new();
            while !end.ends_with(b"0\r\n\r\n") {
                let size = stream.read(&mut buffer).await.unwrap();
                assert!(size > 0, "the connection ended after {received} bytes");
                received += size;
                end.extend_from_slice(&buffer[size.saturating_sub(5)..size]);
                end.drain(..end.len().saturating_sub(5));
            }
            assert!(received > SIZE);
            stream.write_all(OK.as_bytes()).await.unwrap();
            stream
        };
        let (response, _stream) = tokio::join!(test.proxy.handle(post(body), PEER, None), upstream);
        assert_eq!(response.status(), StatusCode::OK);
    });
}

/// A body that the test sends step by step.
fn channel() -> (mpsc::Sender<std::io::Result<Bytes>>, Body) {
    let (sender, receiver) = mpsc::channel(1);
    (sender, Body::from_stream(ReceiverStream::new(receiver)))
}

fn chunk() -> std::io::Result<Bytes> {
    Ok(Bytes::from(vec![b'a'; CHUNK]))
}

/// A chunk that tells when it is written.
struct Watched(Vec<u8>, Arc<AtomicUsize>);

impl AsRef<[u8]> for Watched {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.1.fetch_add(1, Ordering::Relaxed);
    }
}

/// The end of the body is still in the buffer of the connection when the body has ended.
#[test]
fn the_time_for_writing_the_body_does_not_count() {
    let mut test = TestProxy::start("", new_zk_proxy);
    block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        ZK_PREFIX.set(format!("http://{}", listener.local_addr().unwrap()));
        test.proxy = new_zk_proxy();
        let (sender, body) = channel();
        let upstream = async {
            let (mut stream, _) = listener.accept().await.unwrap();
            let written = Arc::new(AtomicUsize::new(0));
            let mut sent = 0;
            while written.load(Ordering::Relaxed) == sent {
                let chunk = Watched(vec![b'a'; CHUNK], written.clone());
                sender.send(Ok(Bytes::from_owner(chunk))).await.unwrap();
                sent += 1;
                for _ in 0..50 {
                    if written.load(Ordering::Relaxed) == sent {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }
            drop(sender);
            // Longer than the timeout.
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let mut received = 0;
            let mut buffer = vec![0; CHUNK];
            while received < sent * CHUNK {
                received += stream.read(&mut buffer).await.unwrap();
            }
            stream.write_all(OK.as_bytes()).await.unwrap();
            stream
        };
        let (response, _stream) = tokio::join!(test.proxy.handle(post(body), PEER, None), upstream);
        assert_eq!(response.status(), StatusCode::OK);
    });
}

#[test]
fn a_body_that_breaks_off_does_not_look_complete() {
    let test = TestProxy::start("", new_zk_proxy);
    test.upstream.set_reply(reply(false));
    block_on(async {
        let (sender, body) = channel();
        let client = async {
            sender.send(chunk()).await.unwrap();
            wait_until(async || test.upstream.is_reading()).await;
            let error = std::io::Error::other("cut");
            sender.send(Err(error)).await.unwrap();
        };
        let (response, ()) = tokio::join!(test.proxy.handle(post(body), PEER, None), client);
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        wait_until(async || !test.upstream.is_reading()).await;
    });
    let received = test.upstream.received();
    assert_eq!(received.len(), 1);
    assert!(received[0].is_cut);
}

/// The client gets the answer at once. The rest of the body goes nowhere, but a part of it is
/// read, because a client may send everything before it looks for an answer.
#[test]
fn an_answer_ends_the_upload() {
    let test = TestProxy::start("", new_zk_proxy);
    test.upstream.set_reply(reply(true));
    block_on(async {
        let (sender, body) = channel();
        sender.send(chunk()).await.unwrap();
        let response = test.proxy.handle(post(body), PEER, None).await;
        assert_eq!(response.status(), StatusCode::OK);
        let answered = Instant::now();
        assert_eq!(to_bytes(response.into_body(), 9).await.unwrap(), "ok");

        // An upload that is about to end may do so.
        wait_until(async || !test.upstream.is_reading()).await;
        assert!(answered.elapsed() >= Duration::from_millis(50));
        assert!(test.upstream.received()[0].is_cut);

        let started = Instant::now();
        let mut chunks = 0;
        while sender.send(chunk()).await.is_ok() {
            chunks += 1;
        }
        assert!((5..=7).contains(&chunks), "{chunks}");
        // Time for the client to read the answer before the connection is closed.
        assert!(started.elapsed() >= Duration::from_millis(500));
    });
}

/// The upstream reads everything that was sent. What it leaves unread resets the connection, and
/// then the error can come before the answer, as in Go.
#[test]
fn an_answer_counts_even_if_the_upstream_closes_the_connection() {
    let mut test = TestProxy::start("", new_zk_proxy);
    block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        ZK_PREFIX.set(format!("http://{}", listener.local_addr().unwrap()));
        test.proxy = new_zk_proxy();
        for _ in 0..20 {
            let (sender, body) = channel();
            sender.send(chunk()).await.unwrap();
            let upstream = async {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut received = Vec::new();
                while !received.ends_with(b"a\r\n") {
                    let size = stream.read_buf(&mut received).await.unwrap();
                    assert!(size > 0, "the connection ended");
                }
                stream.write_all(OK.as_bytes()).await.unwrap();
            };
            let request = test.proxy.handle(post(body), PEER, None);
            let (response, ()) = tokio::join!(request, upstream);
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(to_bytes(response.into_body(), 9).await.unwrap(), "ok");
            drop(sender);
        }
    });
}
