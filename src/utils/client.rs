//! `net/http` as `httpProcess` uses it: `http.Client{}` with the default transport.

use std::collections::BTreeMap;
use std::env;
use std::io;
use std::sync::LazyLock;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{Client, ClientBuilder, Method, NoProxy, Proxy};

use super::net::{dial_error, error_chain, io_error_text};
use super::url::GoUrl;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::strconv::quote;

pub(super) const CONTEXT_DEADLINE_EXCEEDED: &str = "context deadline exceeded";

const MAX_REQUESTS_BY_REDIRECTS: usize = 10;
const DIAL_TIMEOUT: Duration = Duration::from_secs(30);
const IDLE_CONNECTION_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_IDLE_CONNECTIONS_PER_HOST: usize = 2;
/// Every idle connection may be closed already, and the next one is new.
pub(crate) const MAX_ATTEMPTS: usize = MAX_IDLE_CONNECTIONS_PER_HOST + 1;
/// hyper does not let us tell its errors apart by type.
const CLOSED_WITHOUT_RESPONSE: &str = "connection closed before message completed";
/// Go never sends these through a proxy.
const LOOPBACK_HOSTS: &str = "localhost,127.0.0.0/8,::1";

/// No timeout on purpose: the timeout is `types::EXPIRE_HTTP_REQUEST_TS`, which can change.
static HTTP_CLIENT: LazyLock<Result<Client>> = LazyLock::new(|| {
    let redirects = Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REQUESTS_BY_REDIRECTS {
            attempt.error("stopped after 10 redirects")
        } else {
            attempt.follow()
        }
    });
    let builder = default_transport()?
        .user_agent("Go-http-client/1.1")
        .redirect(redirects);
    builder.build().map_err(Error::from_display)
});

/// `http.DefaultTransport`.
pub(crate) fn default_transport() -> Result<ClientBuilder> {
    let mut builder = Client::builder()
        .http1_title_case_headers()
        .connect_timeout(DIAL_TIMEOUT)
        .pool_idle_timeout(IDLE_CONNECTION_TIMEOUT)
        .pool_max_idle_per_host(MAX_IDLE_CONNECTIONS_PER_HOST)
        // Without this, reqwest also reads ALL_PROXY.
        .no_proxy();
    let no_proxy = env_any(["NO_PROXY", "no_proxy"]).unwrap_or_default();
    let no_proxy = NoProxy::from_string(&format!("{LOOPBACK_HOSTS},{no_proxy}"));
    if let Some(url) = env_any(["HTTP_PROXY", "http_proxy"]) {
        let proxy = Proxy::http(url).map_err(Error::from_display)?;
        builder = builder.proxy(proxy.no_proxy(no_proxy.clone()));
    }
    if let Some(url) = env_any(["HTTPS_PROXY", "https_proxy"]) {
        let proxy = Proxy::https(url).map_err(Error::from_display)?;
        builder = builder.proxy(proxy.no_proxy(no_proxy));
    }
    Ok(builder)
}

fn env_any(names: [&str; 2]) -> Option<String> {
    let mut values = names.into_iter().filter_map(|name| env::var(name).ok());
    values.find(|value| !value.is_empty())
}

/// A request that `http.NewRequest` has accepted.
pub(super) struct Request {
    pub(super) method: Method,
    url: GoUrl,
    body: Option<Vec<u8>>,
}

impl Request {
    /// `http.NewRequest`.
    pub(super) fn new(method: Method, url: &str, body: Option<Vec<u8>>) -> Result<Self> {
        Ok(Request {
            method,
            url: GoUrl::parse(url)?,
            body,
        })
    }

    /// `http.Client.Do`. The caller limits the time.
    pub(super) async fn send(
        &self,
        headers: &BTreeMap<String, String>,
    ) -> Result<reqwest::Response> {
        let client = HTTP_CLIENT.as_ref().map_err(|e| self.error(e))?;
        let headers = header_map(headers).map_err(|e| self.error(e))?;
        let url = self.url.to_reqwest().map_err(|e| self.error(e))?;
        let is_replayable = self.method == Method::GET && self.body.is_none();
        let mut attempt = 1;
        loop {
            let mut request = client
                .request(self.method.clone(), url.clone())
                .headers(headers.clone());
            if let Some(body) = &self.body {
                request = request.body(body.clone());
            }
            match request.send().await {
                Ok(response) => return Ok(response),
                Err(e) if attempt < MAX_ATTEMPTS && is_replayable && was_connection_closed(&e) => {
                    attempt += 1;
                }
                Err(e) => return Err(self.error(self.transport_error(&e).await)),
            }
        }
    }

    /// `url.Error`, which `http.Client` puts around every error.
    pub(super) fn error(&self, reason: impl std::fmt::Display) -> Error {
        let method = self.method.as_str();
        let operation = format!("{}{}", &method[..1], method[1..].to_lowercase());
        let url = quote(self.url.display());
        Error::from_display(format!("{operation} {url}: {reason}"))
    }

    async fn transport_error(&self, error: &reqwest::Error) -> String {
        let io_error = find_io_error(error);
        if error.is_connect() {
            let timed_out = io::Error::from(io::ErrorKind::TimedOut);
            let io_error = if error.is_timeout() {
                Some(&timed_out)
            } else {
                io_error.filter(|e| e.raw_os_error().is_some() || error.is_dns())
            };
            if let (Some(io_error), Ok(url)) = (io_error, self.url.to_reqwest()) {
                let host = url.host_str().unwrap_or_default();
                let port = url.port_or_known_default().unwrap_or_default();
                return dial_error(host, port, io_error).await;
            }
        }
        let root_cause = root_cause(error);
        if root_cause == CLOSED_WITHOUT_RESPONSE {
            return "EOF".to_string();
        }
        match io_error.filter(|e| e.raw_os_error().is_some()) {
            // Go also names both addresses here.
            Some(e) => format!("read: {}", io_error_text(e)),
            None => root_cause,
        }
    }
}

/// Whether the server closed the connection before it answered. A GET is sent again then, as in Go's
/// `shouldRetryRequest`. Go also checks that the connection was used before, which reqwest does not
/// tell.
pub(crate) fn was_connection_closed(error: &reqwest::Error) -> bool {
    if error.is_connect() || error.is_timeout() {
        return false;
    }
    root_cause(error) == CLOSED_WITHOUT_RESPONSE
        || find_io_error(error).is_some_and(|e| {
            matches!(
                e.kind(),
                io::ErrorKind::BrokenPipe
                    | io::ErrorKind::ConnectionAborted
                    | io::ErrorKind::ConnectionReset
                    | io::ErrorKind::UnexpectedEof
            )
        })
}

/// The error of `io.ReadAll(resp.Body)`.
pub(super) fn body_error(error: &reqwest::Error) -> Error {
    match find_io_error(error) {
        Some(e) if e.kind() == io::ErrorKind::UnexpectedEof => Error::new("unexpected EOF"),
        Some(e) if e.raw_os_error().is_some() => {
            Error::from_display(format!("read: {}", io_error_text(e)))
        }
        _ => Error::from_display(root_cause(error)),
    }
}

fn find_io_error(error: &reqwest::Error) -> Option<&io::Error> {
    error_chain(error)
        .filter_map(|e| e.downcast_ref::<io::Error>())
        .last()
}

fn root_cause(error: &reqwest::Error) -> String {
    let root = error_chain(error).last();
    root.map_or_else(|| error.to_string(), ToString::to_string)
}

fn header_map(headers: &BTreeMap<String, String>) -> Result<HeaderMap> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        let parsed_name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| {
            let name = quote(name);
            Error::from_display(format!("net/http: invalid header field name {name}"))
        })?;
        let value = HeaderValue::from_str(value).map_err(|_| {
            let name = quote(name);
            Error::from_display(format!("net/http: invalid header field value for {name}"))
        })?;
        map.append(parsed_name, value);
    }
    Ok(map)
}
