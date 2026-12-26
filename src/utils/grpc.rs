//! What `boardd` and `mand` share: a `grpc.ClientConn`, and the package variable `Cli`.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use axum::http::Uri;
use tonic::transport::{Channel, Endpoint};
use tonic::{Code, ConnectError, Request, Response, Status, TimeoutExpired};

use super::net::{dial_error, error_chain};
use crate::gocompat::error::{Error, Result};
use crate::metrics::{code_string, unary_client_interceptor};

pub const ERR_CLI_ALREADY_INIT: Error = Error::new("cli already init");

/// Go gives up a connection attempt after this time.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// Used by Go for an address without a port.
const DEFAULT_PORT: u16 = 443;

/// The answer of a method of a service trait, which has to work as `dyn`.
pub type Reply<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

/// A plaintext connection, opened by the first call and again after it was lost.
pub struct GrpcConnection {
    host: String,
    port: u16,
    /// `None` if the address is invalid. As in Go, that is an error of every call and not of the
    /// start.
    channel: Option<Channel>,
}

impl GrpcConnection {
    /// Needs a tokio runtime.
    pub fn new(address: &str) -> Self {
        let Some((host, port)) = host_and_port(address) else {
            return GrpcConnection {
                host: address.to_string(),
                port: 0,
                channel: None,
            };
        };
        let endpoint = Endpoint::from_shared(format!("http://{host}:{port}")).ok();
        GrpcConnection {
            host,
            port,
            channel: endpoint.map(|e| e.connect_timeout(CONNECT_TIMEOUT).connect_lazy()),
        }
    }

    /// Calls `method`, which is the full name for the metrics. The text of an error is that of
    /// Go's `status.Error`. There is no retry, as in Go.
    pub async fn call<P, R, F>(
        &self,
        method: &str,
        params: P,
        timeout: Option<Duration>,
        invoke: impl FnOnce(Channel, Request<P>) -> F,
    ) -> Result<R>
    where
        F: Future<Output = std::result::Result<Response<R>, Status>>,
    {
        let call = async {
            let Some(channel) = self.channel.clone() else {
                let message = format!("invalid target address {}", self.host);
                return Err(Status::unavailable(message));
            };
            let mut request = Request::new(params);
            let Some(timeout) = timeout else {
                return self.received(invoke(channel, request).await).await;
            };
            // The server gets the timeout too.
            request.set_timeout(timeout);
            let call = invoke(channel, request);
            match tokio::time::timeout(timeout, call).await {
                Ok(result) => self.received(result).await,
                Err(_) => Err(deadline_exceeded()),
            }
        };
        let result = unary_client_interceptor(method, call).await;
        result.map_err(|status| {
            Error::from_display(format!(
                "rpc error: code = {} desc = {}",
                code_string(status.code()),
                status.message()
            ))
        })
    }

    async fn received<R>(
        &self,
        result: std::result::Result<Response<R>, Status>,
    ) -> std::result::Result<R, Status> {
        match result {
            Ok(response) => Ok(response.into_inner()),
            Err(status) => Err(self.go_status(status).await),
        }
    }

    /// tonic has other codes and texts for the errors that do not come from the server.
    async fn go_status(&self, status: Status) -> Status {
        if let Some(message) = message_too_large(&status) {
            return Status::resource_exhausted(message);
        }
        let causes = || error_chain(&status).skip(1);
        if causes().next().is_none() {
            return status;
        }
        if causes().any(|cause| cause.is::<TimeoutExpired>()) {
            return deadline_exceeded();
        }
        let io_error = causes()
            .filter_map(|cause| cause.downcast_ref::<io::Error>())
            .last();
        let is_connect_error = causes().any(|cause| cause.is::<ConnectError>());
        let message = match io_error {
            Some(error) if is_connect_error => {
                let reason = dial_error(&self.host, self.port, error).await;
                if reason.starts_with("dial tcp: lookup ") {
                    return Status::unavailable("name resolver error: produced zero addresses");
                }
                format!(r#"connection error: desc = "transport: Error while dialing: {reason}""#)
            }
            _ => {
                let cause = causes().last().map(ToString::to_string);
                format!("error reading from server: {}", cause.unwrap_or_default())
            }
        };
        Status::new(Code::Unavailable, message)
    }
}

/// tonic ignores a port that is not a number up to 65535 and connects to port 80.
fn host_and_port(address: &str) -> Option<(String, u16)> {
    let uri: Uri = format!("http://{address}").parse().ok()?;
    let host = uri.host()?;
    let port = match uri.authority()?.as_str().strip_prefix(host)? {
        "" => DEFAULT_PORT,
        port => port.strip_prefix(':')?.parse().ok()?,
    };
    Some((host.to_string(), port))
}

fn deadline_exceeded() -> Status {
    Status::deadline_exceeded("context deadline exceeded")
}

/// tonic has no other way to recognize this error.
fn message_too_large(status: &Status) -> Option<String> {
    let sizes = status
        .message()
        .strip_prefix("Error, decoded message length too large: found ")?;
    let (size, limit) = sizes.split_once(" bytes, the limit is: ")?;
    let limit = limit.strip_suffix(" bytes")?;
    Some(format!(
        "grpc: received message larger than max ({size} vs. {limit})"
    ))
}

/// The package variable `Cli`.
pub struct ClientSlot<T: ?Sized + 'static>(RwLock<Option<Arc<T>>>);

impl<T: ?Sized> ClientSlot<T> {
    pub const fn empty() -> Self {
        ClientSlot(RwLock::new(None))
    }

    /// # Panics
    ///
    /// Before `init`, like the nil interface of Go.
    pub fn get(&self) -> Arc<T> {
        let client = self.0.read().unwrap_or_else(PoisonError::into_inner);
        client.clone().expect("init() has been called")
    }

    pub fn init(&self, connect: impl FnOnce() -> Arc<T>) -> Result<()> {
        let mut client = self.0.write().unwrap_or_else(PoisonError::into_inner);
        if client.is_some() {
            return Err(ERR_CLI_ALREADY_INIT);
        }
        *client = Some(connect());
        Ok(())
    }

    #[cfg(test)]
    fn swap(&self, client: Option<Arc<T>>) -> Option<Arc<T>> {
        let mut current = self.0.write().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut current, client)
    }

    /// The caller holds `testutil::serial()`, or a guard that contains it, for as long as the
    /// replacement.
    #[cfg(test)]
    pub fn replace(&'static self, client: Arc<T>) -> ClientGuard<T> {
        ClientGuard {
            slot: self,
            previous: self.swap(Some(client)),
        }
    }
}

/// Puts the previous client back when it is dropped.
#[cfg(test)]
#[must_use = "the client is restored when this is dropped"]
pub struct ClientGuard<T: ?Sized + 'static> {
    slot: &'static ClientSlot<T>,
    previous: Option<Arc<T>>,
}

#[cfg(test)]
impl<T: ?Sized> Drop for ClientGuard<T> {
    fn drop(&mut self) {
        self.slot.swap(self.previous.take());
    }
}
