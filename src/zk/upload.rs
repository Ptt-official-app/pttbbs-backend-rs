//! The body of a request on its way from the client to the upstream.

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::Error;
use axum::body::{Body, BodyDataStream, Bytes};
use tokio::sync::oneshot;
use tonic::codegen::tokio_stream::{Stream, StreamExt};

/// `maxWriteWaitBeforeConnReuse` of `net/http`.
const WAIT_AFTER_ANSWER: Duration = Duration::from_millis(50);
/// `maxPostHandlerReadBytes` of `net/http`.
const MAX_UNUSED_BYTES: usize = 256 << 10;
/// `rstAvoidanceDelay` of `net/http`.
const WAIT_BEFORE_CLOSE: Duration = Duration::from_millis(500);

pub type Guard = oneshot::Sender<()>;

/// Waits until something was dropped.
pub struct Dropped(oneshot::Receiver<()>);

impl Dropped {
    fn new() -> (Guard, Self) {
        let (guard, receiver) = oneshot::channel();
        (guard, Dropped(receiver))
    }

    pub async fn wait(self) {
        // An error is what dropping the sender gives.
        let _ = self.0.await;
    }
}

/// A body that can carry a guard.
pub fn guarded(body: reqwest::Body, guard: Guard) -> reqwest::Body {
    // A response is a body as well, one that has room for other things.
    let mut carrier = axum::http::Response::new(body);
    carrier.extensions_mut().insert(Arc::new(guard));
    reqwest::Body::wrap(carrier)
}

/// No body, and when it was sent or given up.
pub fn empty() -> (reqwest::Body, Dropped) {
    let (guard, is_sent) = Dropped::new();
    (guarded(reqwest::Body::from(""), guard), is_sent)
}

/// What is left of the body of the client. It is `None` after the end.
type Rest = Arc<Mutex<Option<BodyDataStream>>>;

struct Upload {
    rest: Rest,
    is_over: oneshot::Receiver<()>,
    /// Shared with the chunks that are not sent yet.
    is_sent: Option<Arc<Guard>>,
}

/// The body for the upstream and when it was sent or given up. The caller drops the guard when
/// the client has the answer: what is left of the body then does not go to the upstream.
pub fn start(body: Body) -> (reqwest::Body, Dropped, Guard) {
    let (sent_guard, is_sent) = Dropped::new();
    let (answer_guard, is_answered) = Dropped::new();
    let (over_guard, is_over) = oneshot::channel();
    let rest = Arc::new(Mutex::new(Some(body.into_data_stream())));
    let upload = Upload {
        rest: rest.clone(),
        is_over,
        is_sent: Some(Arc::new(sent_guard)),
    };
    tokio::spawn(async move {
        is_answered.wait().await;
        tokio::time::sleep(WAIT_AFTER_ANSWER).await;
        let body = rest.lock().unwrap().take();
        drop(over_guard);
        if let Some(body) = body {
            discard(body).await;
        }
    });
    (reqwest::Body::wrap_stream(upload), is_sent, answer_guard)
}

/// Closing a connection with unread bytes may cost the client the answer.
async fn discard(mut body: BodyDataStream) {
    let mut size = 0;
    while let Some(Ok(chunk)) = body.next().await {
        size += chunk.len();
        if size > MAX_UNUSED_BYTES {
            tokio::time::sleep(WAIT_BEFORE_CLOSE).await;
            return;
        }
    }
}

impl Stream for Upload {
    type Item = Result<Bytes, Error>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        let mut rest = this.rest.lock().unwrap();
        let Some(body) = rest.as_mut() else {
            return Poll::Ready(this.is_sent.take().map(|_| Err(cut())));
        };
        // For the wake-up: `rest` is empty when this is ready.
        let _ = Pin::new(&mut this.is_over).poll(context);
        let chunk = ready!(Pin::new(body).poll_next(context));
        if !matches!(chunk, Some(Ok(_))) {
            *rest = None;
        }
        let is_sent = match chunk {
            Some(Ok(_)) => this.is_sent.clone(),
            _ => this.is_sent.take(),
        };
        Poll::Ready(chunk.map(|chunk| {
            chunk.map(|bytes| {
                Bytes::from_owner(Chunk {
                    bytes,
                    _is_sent: is_sent,
                })
            })
        }))
    }
}

fn cut() -> Error {
    Error::new(std::io::Error::other(
        "the request was answered before its end",
    ))
}

/// The connection drops a chunk when it has written it.
struct Chunk {
    bytes: Bytes,
    _is_sent: Option<Arc<Guard>>,
}

impl AsRef<[u8]> for Chunk {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}
