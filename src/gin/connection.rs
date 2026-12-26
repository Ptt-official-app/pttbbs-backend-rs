//! A connection to a server of `net/http` with a `ReadTimeout`, for `axum::serve`.
//!
//! hyper drops the answer when it learns that the client has closed its sending side, or that the
//! time is over, while a request is handled. So this keeps it from hyper until the client has the
//! answer, and only tells who reads the body.

use std::io;
use std::net::SocketAddr;
use std::ops::{Deref, DerefMut};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker, ready};
use std::time::Duration;

use axum::body::{Body, BodyDataStream, Bytes, HttpBody};
use axum::extract::Request;
use axum::response::Response;
use axum::serve::Listener;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, Sleep};
use tonic::codegen::tokio_stream::Stream;

use super::preface::{Http2Preface, PrefaceReader};
use crate::gocompat::error::Error;

const ERR_UNEXPECTED_EOF: Error = Error::new("unexpected EOF");
/// Go also names the addresses of the connection.
const ERR_TIMEOUT: Error = Error::new("i/o timeout");

/// `net/http` waits for so many bytes before the time for the next request starts.
const FIRST_BYTES: usize = 4;

/// Gives each request `read_timeout` to arrive, and the client as long to begin with the next one.
pub struct HttpListener {
    pub listener: TcpListener,
    pub read_timeout: Duration,
}

impl Listener for HttpListener {
    type Io = HttpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (HttpStream, SocketAddr) {
        let (stream, address) = Listener::accept(&mut self.listener).await;
        // Go does so, too. After an error the connection is of no use anyway.
        let _ = stream.set_nodelay(true);
        let stream = HttpStream {
            stream,
            read_timeout: self.read_timeout,
            deadline: Box::pin(tokio::time::sleep(self.read_timeout)),
            preface: PrefaceReader::default(),
            is_end_postponed: false,
            exchange: Exchange::default(),
        };
        // A socket for both versions of IP sees a client with IPv4 as `::ffff:192.0.2.1`.
        let address = match address.ip().to_canonical() {
            ip if ip == address.ip() => address,
            ip => SocketAddr::new(ip, address.port()),
        };
        (stream, address)
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }
}

/// In the extensions of an answer: all bytes that the client gets, also for `HEAD`. The answer has to
/// end the connection.
#[derive(Clone)]
pub struct RawAnswer(pub Bytes);

/// What a connection and the bodies of its current request and answer know of each other.
#[derive(Clone, Default)]
pub struct Exchange(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    phase: Phase,
    /// Why the rest of the body does not arrive.
    broken: Option<Error>,
    body_reader: Option<Waker>,
    has_http2_preface: bool,
    /// What is left of a [`RawAnswer`].
    raw_answer: Option<Bytes>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// The head of a request is on its way.
    #[default]
    Head,
    Handling,
    /// hyper has the whole answer, but the client may not.
    Answered,
    /// Only so many bytes of the next request have arrived.
    Idle(usize),
}

impl Exchange {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The request as its handler gets it.
    pub fn begin(&self, request: Request) -> Request {
        let has_http2_preface = {
            let mut state = self.lock();
            state.phase = Phase::Handling;
            state.broken = None;
            std::mem::take(&mut state.has_http2_preface)
        };
        let mut request = request.map(|body| match body.is_end_stream() {
            true => body,
            false => Body::new(Pin::new(RequestBody {
                body,
                exchange: Some(self.clone()),
            })),
        });
        if has_http2_preface {
            request.extensions_mut().insert(Http2Preface);
        }
        request
    }

    /// The answer as hyper gets it.
    pub fn end(&self, response: Response) -> Response {
        let (mut parts, body) = response.into_parts();
        if let Some(RawAnswer(bytes)) = parts.extensions.remove() {
            // hyper asks for the next request after it has flushed everything before it.
            self.lock().raw_answer = Some(bytes);
        }
        // A response is a body as well, one that has room for other things.
        let mut carrier = Response::new(body);
        carrier
            .extensions_mut()
            .insert(Arc::new(EndOfAnswer(self.clone())));
        Response::from_parts(parts, Body::new(carrier))
    }

    fn break_body(&self, reason: Error) {
        let mut state = self.lock();
        state.broken.get_or_insert(reason);
        if let Some(reader) = state.body_reader.take() {
            reader.wake();
        }
    }
}

struct EndOfAnswer(Exchange);

impl Drop for EndOfAnswer {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        if state.phase == Phase::Handling {
            state.phase = Phase::Answered;
        }
    }
}

struct RequestBody {
    body: Body,
    /// `None` once the body is a [`BreakableStream`].
    exchange: Option<Exchange>,
}

impl Deref for RequestBody {
    type Target = Body;

    fn deref(&self) -> &Body {
        &self.body
    }
}

/// Only reading needs a mutable body. Until then, it tells the length that the client has declared.
impl DerefMut for RequestBody {
    fn deref_mut(&mut self) -> &mut Body {
        if let Some(exchange) = self.exchange.take() {
            let body = std::mem::take(&mut self.body).into_data_stream();
            self.body = Body::from_stream(BreakableStream { body, exchange });
        }
        &mut self.body
    }
}

struct BreakableStream {
    body: BodyDataStream,
    exchange: Exchange,
}

impl Stream for BreakableStream {
    type Item = Result<Bytes, axum::Error>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        // Asked for before the poll, because hyper may still have a part of the body, or its end.
        let broken = {
            let mut state = self.exchange.lock();
            state.body_reader = Some(context.waker().clone());
            state.broken.clone()
        };
        match (Pin::new(&mut self.body).poll_next(context), broken) {
            (Poll::Pending, Some(reason)) => Poll::Ready(Some(Err(axum::Error::new(reason)))),
            (poll, _) => poll,
        }
    }
}

pub struct HttpStream {
    stream: TcpStream,
    read_timeout: Duration,
    deadline: Pin<Box<Sleep>>,
    preface: PrefaceReader,
    is_end_postponed: bool,
    exchange: Exchange,
}

impl HttpStream {
    pub fn exchange(&self) -> &Exchange {
        &self.exchange
    }

    fn restart_deadline(&mut self, context: &mut Context<'_>) {
        let deadline = Instant::now() + self.read_timeout;
        self.deadline.as_mut().reset(deadline);
        // Only a timer that was polled wakes the connection.
        let _ = self.deadline.as_mut().poll(context);
    }

    /// Whether hyper has to ask again before it learns that the connection ends. It asks for more
    /// between reading the head of a request and handing it on, when the phase is not known yet.
    fn postpones_end(&mut self, context: &mut Context<'_>) -> bool {
        self.is_end_postponed = !self.is_end_postponed;
        if self.is_end_postponed {
            context.waker().wake_by_ref();
        }
        self.is_end_postponed
    }

    fn poll_read_while_handling(
        &mut self,
        is_over: bool,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if is_over {
            self.exchange.break_body(ERR_TIMEOUT);
            return Poll::Pending;
        }
        let length = buffer.filled().len();
        let poll = Pin::new(&mut self.stream).poll_read(context, buffer);
        if matches!(poll, Poll::Ready(Ok(()))) && buffer.filled().len() == length {
            self.exchange.break_body(ERR_UNEXPECTED_EOF);
            return Poll::Pending;
        }
        poll
    }

    /// Writes the [`RawAnswer`] and says that `length` bytes of hyper are written. `None` without
    /// such an answer.
    fn poll_write_raw(
        &mut self,
        context: &mut Context<'_>,
        length: usize,
    ) -> Option<Poll<io::Result<usize>>> {
        let mut state = self.exchange.lock();
        let bytes = state.raw_answer.as_mut()?;
        while !bytes.is_empty() {
            match Pin::new(&mut self.stream).poll_write(context, bytes) {
                Poll::Ready(Ok(0)) => {
                    return Some(Poll::Ready(Err(io::ErrorKind::WriteZero.into())));
                }
                Poll::Ready(Ok(n_written)) => drop(bytes.split_to(n_written)),
                poll => return Some(poll),
            }
        }
        Some(Poll::Ready(Ok(length)))
    }
}

impl AsyncRead for HttpStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let is_over = self.deadline.as_mut().poll(context).is_ready();
        let phase = self.exchange.lock().phase;
        if matches!(phase, Phase::Handling | Phase::Answered) {
            return self.poll_read_while_handling(is_over, context, buffer);
        }
        if is_over {
            return match self.postpones_end(context) {
                true => Poll::Pending,
                false => Poll::Ready(Err(io::ErrorKind::TimedOut.into())),
            };
        }

        let length = buffer.filled().len();
        ready!(Pin::new(&mut self.stream).poll_read(context, buffer))?;
        let bytes = &mut buffer.filled_mut()[length..];
        if bytes.is_empty() {
            return match self.postpones_end(context) {
                true => Poll::Pending,
                false => Poll::Ready(Ok(())),
            };
        }
        if self.preface.read(bytes) {
            self.exchange.lock().has_http2_preface = true;
        }
        if let Phase::Idle(n_read) = phase {
            let n_read = n_read + bytes.len();
            let is_begun = n_read >= FIRST_BYTES;
            self.exchange.lock().phase = match is_begun {
                true => Phase::Head,
                false => Phase::Idle(n_read),
            };
            if is_begun {
                self.restart_deadline(context);
            }
        }
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for HttpStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.poll_write_raw(context, data.len()) {
            Some(poll) => poll,
            None => Pin::new(&mut self.stream).poll_write(context, data),
        }
    }

    /// hyper only flushes when it has written everything that it has.
    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        ready!(Pin::new(&mut self.stream).poll_flush(context))?;
        let is_answered = {
            let mut state = self.exchange.lock();
            let is_answered = state.phase == Phase::Answered;
            if is_answered {
                state.phase = Phase::Idle(0);
                // hyper does not read again by itself after it was told to wait.
                if state.broken.take().is_some() {
                    context.waker().wake_by_ref();
                }
            }
            is_answered
        };
        if is_answered {
            self.is_end_postponed = false;
            self.restart_deadline(context);
        }
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        data: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let length = data.iter().map(|part| part.len()).sum();
        match self.poll_write_raw(context, length) {
            Some(poll) => poll,
            None => Pin::new(&mut self.stream).poll_write_vectored(context, data),
        }
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }
}
