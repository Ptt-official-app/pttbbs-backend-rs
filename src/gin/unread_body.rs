//! The part of a body that no handler has read. A client can only send its next request over the
//! same connection when somebody reads it.

use std::future::poll_fn;
use std::ops::{Deref, DerefMut};
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use axum::body::{Body, Bytes, HttpBody};
use axum::extract::Request;
use axum::http::header::{CONNECTION, EXPECT, HeaderValue};
use axum::http::{Method, Version};
use axum::response::Response;
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::zk::contains_token;

/// `maxPostHandlerReadBytes` of `net/http`.
const MAX_UNREAD_BYTES: u64 = 256 << 10;
/// `rstAvoidanceDelay` of `net/http`: closing a connection with unread bytes at once may cost the
/// client the answer.
const WAIT_BEFORE_CLOSE: Duration = Duration::from_millis(500);

struct Shared {
    body: Body,
    is_begun: bool,
}

/// The body as the handler has it. It keeps the length that the client has declared.
struct Lent(OwnedMutexGuard<Shared>);

impl Deref for Lent {
    type Target = Body;

    fn deref(&self) -> &Body {
        &self.0.body
    }
}

/// Only reading needs a mutable body.
impl DerefMut for Lent {
    fn deref_mut(&mut self) -> &mut Body {
        self.0.is_begun = true;
        &mut self.0.body
    }
}

/// Gets the body back when the handler drops it.
pub struct UnreadBody {
    shared: Arc<Mutex<Shared>>,
    /// The client waits for `100 Continue`, which reading causes.
    is_expected: bool,
}

/// The second value is `None` if there is no next request over the connection anyway.
pub fn lend(request: Request) -> (Request, Option<UnreadBody>) {
    if !keeps_connection(&request) || request.body().is_end_stream() {
        return (request, None);
    }
    let expect = request.headers().get(EXPECT);
    let is_expected = expect.is_some_and(|value| {
        value.as_bytes().eq_ignore_ascii_case(b"100-continue")
            && request.version() == Version::HTTP_11
    });
    let (parts, body) = request.into_parts();
    let shared = Arc::new(Mutex::new(Shared {
        body,
        is_begun: false,
    }));
    let lent = shared.clone().try_lock_owned();
    let lent = Lent(lent.expect("nobody else has the lock yet"));
    let request = Request::from_parts(parts, Body::new(Pin::new(lent)));
    let unread = UnreadBody {
        shared,
        is_expected,
    };
    (request, Some(unread))
}

fn keeps_connection(request: &Request) -> bool {
    let has_token = |token| contains_token(request.headers(), &CONNECTION, token);
    match request.version() {
        _ if request.method() == Method::CONNECT || has_token("close") => false,
        Version::HTTP_11 => true,
        Version::HTTP_10 => has_token("keep-alive"),
        _ => false,
    }
}

impl UnreadBody {
    /// Reads the rest, or tells the client that the connection ends.
    pub async fn settle(self, mut response: Response) -> Response {
        if contains_token(response.headers(), &CONNECTION, "close") {
            return response;
        }
        // The proxy to the ZK verifier may still have it. It takes care of the rest itself.
        let Ok(mut shared) = self.shared.try_lock_owned() else {
            return response;
        };
        if self.is_expected {
            if !(shared.is_begun && is_at_end(&mut shared.body).await) {
                announce_close(&mut response);
            }
            return response;
        }
        let rest = match shared.body.size_hint().lower() < MAX_UNREAD_BYTES {
            true => discard(&mut shared.body, MAX_UNREAD_BYTES).await,
            false => Rest::TooLong,
        };
        if rest != Rest::Nothing {
            announce_close(&mut response);
        }
        if rest == Rest::TooLong {
            tokio::spawn(async move {
                tokio::time::sleep(WAIT_BEFORE_CLOSE).await;
                drop(shared);
            });
        }
        response
    }
}

pub fn announce_close(response: &mut Response) {
    let headers = response.headers_mut();
    headers.insert(CONNECTION, HeaderValue::from_static("close"));
}

/// What follows the part of a body that was discarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    Nothing,
    TooLong,
    Broken,
}

/// Reads a body to its end, unless it is broken or has more bytes than `limit`.
pub async fn discard(body: &mut Body, limit: u64) -> Rest {
    let mut length = 0;
    while let Some(frame) = poll_fn(|context| Pin::new(&mut *body).poll_frame(context)).await {
        let Ok(frame) = frame else {
            return Rest::Broken;
        };
        length += frame.data_ref().map_or(0, Bytes::len) as u64;
        if length > limit {
            return Rest::TooLong;
        }
    }
    Rest::Nothing
}

/// Without waiting for more of it.
async fn is_at_end(body: &mut Body) -> bool {
    poll_fn(|context| {
        let next = Pin::new(&mut *body).poll_frame(context);
        Poll::Ready(matches!(next, Poll::Ready(None)))
    })
    .await
}
