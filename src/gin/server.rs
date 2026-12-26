//! `http.Server` with its `ListenAndServe` and `Shutdown`.

use std::convert::Infallible;
use std::future::{Ready, ready};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::extract::Request;
use axum::response::Response;
use axum::serve::IncomingStream;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;
use tower::Service;

use super::connection::{Exchange, HttpListener};
use crate::gocompat::error::Error;
use crate::utils::net::io_error_text;

/// The address of an `http.Server` without one.
const DEFAULT_ADDRESS: &str = ":80";

/// `net.Listen("tcp", address)` with the address of an `http.Server`, such as `localhost:3457`. All
/// addresses of the machine are `:3457`, `[::]:3457` or `0.0.0.0:3457`, each for IPv4 and IPv6.
pub async fn listen(address: &str) -> Result<TcpListener, Error> {
    let fail = |text: String| Error::from_display(format!("listen tcp{text}"));
    let address = if address.is_empty() {
        DEFAULT_ADDRESS
    } else {
        address
    };
    let (host, port) = split_host_port(address).map_err(|text| fail(format!(": {text}")))?;
    let is_every_address = host.is_empty()
        || host == Ipv4Addr::UNSPECIFIED.to_string()
        || host == Ipv6Addr::UNSPECIFIED.to_string();
    if is_every_address {
        let listener = match TcpListener::bind((Ipv6Addr::UNSPECIFIED, port)).await {
            // The machine may have no IPv6.
            Err(e) if ![ErrorKind::AddrInUse, ErrorKind::PermissionDenied].contains(&e.kind()) => {
                TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await
            }
            listener => listener,
        };
        return listener.map_err(|e| fail(format!(" {address}: bind: {}", io_error_text(&e))));
    }

    let addresses = tokio::net::lookup_host((host, port)).await;
    let addresses: Vec<SocketAddr> = addresses.map(Iterator::collect).unwrap_or_default();
    let mut candidates = addresses.iter().filter(|address| address.is_ipv4());
    let Some(address) = candidates.next().or(addresses.first()) else {
        return Err(fail(format!(": lookup {host}: no such host")));
    };
    let listener = TcpListener::bind(address).await;
    listener.map_err(|e| fail(format!(" {address}: bind: {}", io_error_text(&e))))
}

/// `net.SplitHostPort` with the port as a number. The error is the text of the reason.
pub(super) fn split_host_port(address: &str) -> Result<(&str, u16), String> {
    let fail = |reason: &str| format!("address {address}: {reason}");
    let (host, port) = address
        .rsplit_once(':')
        .ok_or_else(|| fail("missing port in address"))?;
    let host = match address.strip_prefix('[') {
        Some(rest) => match rest.split_once(']') {
            None => return Err(fail("missing ']' in address")),
            Some((host, rest)) if rest.strip_prefix(':') == Some(port) => host,
            Some((_, rest)) if rest.starts_with(':') => {
                return Err(fail("too many colons in address"));
            }
            Some(_) => return Err(fail("missing port in address")),
        },
        None if host.contains(':') => return Err(fail("too many colons in address")),
        None => host,
    };
    let port = match port.parse::<i64>() {
        _ if port.is_empty() => 0,
        Ok(number) => u16::try_from(number).map_err(|_| format!("address {port}: invalid port"))?,
        Err(_) => return Err(format!("lookup tcp/{port}: unknown port")),
    };
    Ok((host, port))
}

/// The times of an `http.Server`.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    /// `ReadTimeout` and `ReadHeaderTimeout`. It is also how long a connection may be idle.
    pub read: Duration,
    /// How long `Shutdown` waits for the requests that are being handled.
    pub shutdown: Duration,
}

/// Answers requests until `shutdown` is true or its sender is gone. Then it accepts no connection
/// any more, closes those without a request, and returns when the others and their requests have
/// ended or their time is over. As in Go, those that are left go on.
pub async fn serve<M, S>(
    listener: TcpListener,
    router: M,
    timeouts: Timeouts,
    mut shutdown: watch::Receiver<bool>,
) where
    M: for<'a> Service<
            IncomingStream<'a, HttpListener>,
            Response = S,
            Error = Infallible,
            Future = Ready<Result<S, Infallible>>,
        > + Send
        + 'static,
    S: Service<Request, Response = Response, Error = Infallible> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    let listener = HttpListener {
        listener,
        read_timeout: timeouts.read,
    };
    let (handling, mut all_handled) = mpsc::channel(1);
    let router = WatchedRouter {
        router,
        handling: Handling(handling),
    };
    let mut is_told = shutdown.clone();
    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        let _ = is_told.wait_for(|is_done| *is_done).await;
    });
    let server = tokio::spawn(server.into_future());
    let _ = shutdown.wait_for(|is_done| *is_done).await;
    let ended = async {
        let _ = server.await;
        // hyper forgets a request when its client is gone.
        all_handled.recv().await;
    };
    let _ = timeout(timeouts.shutdown, ended).await;
}

/// In the extensions of a request. [`serve`] waits until every copy is dropped, so a task that goes
/// on without the client has to keep it.
#[derive(Debug, Clone)]
pub struct Handling(#[expect(dead_code)] mpsc::Sender<Infallible>);

/// Tells each connection about its requests.
struct WatchedRouter<M> {
    router: M,
    handling: Handling,
}

impl<'a, M, S> Service<IncomingStream<'a, HttpListener>> for WatchedRouter<M>
where
    M: Service<
            IncomingStream<'a, HttpListener>,
            Response = S,
            Error = Infallible,
            Future = Ready<Result<S, Infallible>>,
        >,
{
    type Response = WatchedConnection<S>;
    type Error = Infallible;
    type Future = Ready<Result<Self::Response, Infallible>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.router.poll_ready(context)
    }

    fn call(&mut self, stream: IncomingStream<'a, HttpListener>) -> Self::Future {
        let exchange = stream.io().exchange().clone();
        let handling = self.handling.clone();
        let service = self.router.call(stream).into_inner();
        ready(service.map(|service| WatchedConnection {
            service,
            exchange,
            handling,
        }))
    }
}

#[derive(Clone)]
struct WatchedConnection<S> {
    service: S,
    exchange: Exchange,
    handling: Handling,
}

impl<S> Service<Request> for WatchedConnection<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = Pin<Box<dyn Future<Output = Result<Response, Infallible>> + Send>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.service.poll_ready(context)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let exchange = self.exchange.clone();
        let mut request = exchange.begin(request);
        request.extensions_mut().insert(self.handling.clone());
        let answer = self.service.call(request);
        Box::pin(async move { Ok(exchange.end(answer.await?)) })
    }
}
