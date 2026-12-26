//! A fake upstream HTTP server, Go's `httptest.NewServer`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::to_bytes;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::block_on;

/// What the server saw.
#[derive(Debug, Clone)]
pub struct ReceivedRequest {
    pub method: String,
    /// Path and query as they were sent.
    pub target: String,
    pub headers: HeaderMap,
    pub body: String,
}

impl ReceivedRequest {
    /// The value of a header, or an empty string.
    pub fn header(&self, name: &str) -> &str {
        let value = self.headers.get(name);
        value.map_or("", |value| value.to_str().unwrap())
    }
}

#[derive(Debug, Clone)]
pub struct Answer {
    pub status_code: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: String,
    pub delay: Duration,
}

impl Answer {
    pub fn new(status_code: u16, body: &str) -> Self {
        Answer {
            status_code,
            headers: Vec::new(),
            body: body.to_string(),
            delay: Duration::ZERO,
        }
    }
}

/// Stops when it is dropped.
pub struct HttpServer {
    pub url: String,
    received: Arc<Mutex<Vec<ReceivedRequest>>>,
    server: JoinHandle<()>,
}

impl HttpServer {
    /// Answers every request with the result of `answer`.
    pub fn start(answer: impl Fn(&ReceivedRequest) -> Answer + Send + Sync + 'static) -> Self {
        let received: Arc<Mutex<Vec<ReceivedRequest>>> = Arc::default();
        let log = received.clone();
        let answer = Arc::new(answer);
        let router = Router::new().fallback(async move |request: Request| {
            let (parts, body) = request.into_parts();
            let body = to_bytes(body, usize::MAX).await.unwrap();
            let request = ReceivedRequest {
                method: parts.method.to_string(),
                target: parts.uri.path_and_query().unwrap().to_string(),
                headers: parts.headers,
                body: String::from_utf8(body.to_vec()).unwrap(),
            };
            let answer = answer(&request);
            log.lock().unwrap().push(request);
            tokio::time::sleep(answer.delay).await;
            let mut headers = HeaderMap::new();
            for (name, value) in answer.headers {
                headers.insert(name, value.parse().unwrap());
            }
            let status = StatusCode::from_u16(answer.status_code).unwrap();
            (status, headers, answer.body)
        });
        block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let server = tokio::spawn(async { axum::serve(listener, router).await.unwrap() });
            HttpServer {
                url,
                received,
                server,
            }
        })
    }

    pub fn answering(status_code: u16, body: &str) -> Self {
        let answer = Answer::new(status_code, body);
        Self::start(move |_| answer.clone())
    }

    /// The requests since the last call.
    pub fn received(&self) -> Vec<ReceivedRequest> {
        std::mem::take(&mut self.received.lock().unwrap())
    }

    /// The only request since the last call.
    pub fn received_one(&self) -> ReceivedRequest {
        let mut received = self.received();
        assert_eq!(received.len(), 1, "{received:?}");
        received.remove(0)
    }
}

impl Drop for HttpServer {
    fn drop(&mut self) {
        self.server.abort();
    }
}
