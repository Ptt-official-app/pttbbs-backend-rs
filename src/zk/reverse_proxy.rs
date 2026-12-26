//! `httputil.ReverseProxy` with the `Rewrite` function of `zk/zk.go`.

use std::net::IpAddr;

use axum::body::{Body, Bytes, HttpBody};
use axum::http::header::{
    ACCEPT_ENCODING, AUTHORIZATION, CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, FORWARDED,
    HOST, HeaderName, HeaderValue, PROXY_AUTHENTICATE, PROXY_AUTHORIZATION, RANGE, TE, TRAILER,
    TRANSFER_ENCODING, UPGRADE, USER_AGENT,
};
use axum::http::uri::Authority;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder};
use tonic::codegen::tokio_stream::StreamExt;

use super::upload::{self, Dropped};
use crate::gocompat::Duration;
use crate::gocompat::binding::parse_query;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::query;
use crate::utils::client::{MAX_ATTEMPTS, default_transport, was_connection_closed};
use crate::utils::url::{GoUrl, escaped_path};

pub type Response = axum::http::Response<Body>;

const CSRF_TOKEN: HeaderName = HeaderName::from_static("x-csrftoken");
const X_FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");
const X_FORWARDED_HOST: HeaderName = HeaderName::from_static("x-forwarded-host");
const X_FORWARDED_PROTO: HeaderName = HeaderName::from_static("x-forwarded-proto");

const HOP_HEADERS: [HeaderName; 9] = [
    CONNECTION,
    HeaderName::from_static("proxy-connection"),
    HeaderName::from_static("keep-alive"),
    PROXY_AUTHENTICATE,
    PROXY_AUTHORIZATION,
    TE,
    TRAILER,
    TRANSFER_ENCODING,
    UPGRADE,
];

pub struct ReverseProxy {
    /// Without query and without a slash at its end.
    target: String,
    target_query: String,
    response_header_timeout: Duration,
    /// Asks for gzip and unpacks it, for clients that do not ask for a compression themselves.
    unpacking_client: Result<Client>,
    client: Result<Client>,
}

impl ReverseProxy {
    pub fn new(target: &str, response_header_timeout: Duration) -> Self {
        let (target, _) = target.split_once('#').unwrap_or((target, ""));
        let (target, target_query) = target.split_once('?').unwrap_or((target, ""));
        let new_client = |gzip: bool| {
            let builder = default_transport()?.redirect(Policy::none()).gzip(gzip);
            builder.build().map_err(Error::from_display)
        };
        ReverseProxy {
            target: target.strip_suffix('/').unwrap_or(target).to_string(),
            target_query: target_query.to_string(),
            response_header_timeout,
            unpacking_client: new_client(true),
            client: new_client(false),
        }
    }

    /// The answer of the upstream, without its hop-by-hop headers. `peer` is the other end of the
    /// connection that the request came from.
    pub async fn forward(&self, request: Request<Body>, peer: IpAddr) -> Result<Response> {
        let (parts, body) = request.into_parts();
        let url = self.url(parts.uri.path(), parts.uri.query())?;
        let host = match parts.uri.authority() {
            Some(authority) => HeaderValue::from_str(without_userinfo(authority)).ok(),
            None => parts.headers.get(HOST).cloned(),
        };
        let host = host.unwrap_or(HeaderValue::from_static(""));
        let mut headers = upstream_headers(parts.headers, &host, peer)?;
        let asks_for_compression = headers
            .get(ACCEPT_ENCODING)
            .is_some_and(|value| !value.is_empty());
        let is_passed_on =
            asks_for_compression || headers.contains_key(RANGE) || parts.method == Method::HEAD;
        let client = if is_passed_on {
            &self.client
        } else {
            headers.append(ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
            &self.unpacking_client
        };
        let client = client.as_ref().map_err(Clone::clone)?;

        let length = body.size_hint().exact();
        match length {
            Some(0) if !expects_length(&parts.method) => {}
            Some(length) => {
                headers.insert(CONTENT_LENGTH, length.into());
            }
            None => {
                headers.insert(TRANSFER_ENCODING, HeaderValue::from_static("chunked"));
            }
        }
        let request = |body| {
            let request = client.request(parts.method.clone(), url.clone());
            request.headers(headers.clone()).body(body)
        };
        if length != Some(0) {
            let (body, is_sent, unanswered) = upload::start(body);
            let response = self.response_to(request(body), is_sent).await?;
            let response = response.map_err(|e| Error::from_display(error_text(&e)))?;
            return client_response(response, Some(unanswered));
        }
        let mut attempt = 1;
        loop {
            let (body, is_sent) = upload::empty();
            match self.response_to(request(body), is_sent).await? {
                Ok(response) => return client_response(response, None),
                Err(e)
                    if attempt < MAX_ATTEMPTS
                        && parts.method == Method::GET
                        && was_connection_closed(&e) =>
                {
                    attempt += 1;
                }
                Err(e) => return Err(Error::from_display(error_text(&e))),
            }
        }
    }

    /// Fails at `Transport.ResponseHeaderTimeout`, which starts when the request is sent. There is
    /// none if it is not positive.
    async fn response_to(
        &self,
        request: RequestBuilder,
        is_sent: Dropped,
    ) -> Result<reqwest::Result<reqwest::Response>> {
        let times_out = async {
            is_sent.wait().await;
            if self.response_header_timeout.0 <= 0 {
                std::future::pending::<()>().await;
            }
            tokio::time::sleep(self.response_header_timeout.to_std()).await;
        };
        tokio::select! {
            response = request.send() => Ok(response),
            () = times_out => Err(Error::new("net/http: timeout awaiting response headers")),
        }
    }

    /// `SetURL`
    fn url(&self, path: &str, query: Option<&str>) -> Result<reqwest::Url> {
        if let Err(e) = GoUrl::parse(&self.target) {
            panic!("the target of the proxy is no URL: {e}");
        }
        let path = escaped_path(path).map_err(Error::from_display)?;
        let is_only_mark = query == Some("");
        let query = clean_query_params(query.unwrap_or_default());
        let separator = if query.is_empty() || self.target_query.is_empty() {
            ""
        } else {
            "&"
        };
        let query = format!("{}{separator}{query}", self.target_query);
        let mark = if query.is_empty() && !is_only_mark {
            ""
        } else {
            "?"
        };
        let url = GoUrl::parse(&format!("{}{path}{mark}{query}", self.target))?;
        let mut url = url.to_reqwest()?;
        // reqwest would log in with them. An error is a URL that cannot have them.
        let _ = url.set_username("");
        let _ = url.set_password(None);
        Ok(url)
    }
}

fn without_userinfo(authority: &Authority) -> &str {
    let authority = authority.as_str();
    authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host)
}

fn upstream_headers(mut headers: HeaderMap, host: &HeaderValue, peer: IpAddr) -> Result<HeaderMap> {
    let accepts_trailers = contains_token(&headers, &TE, "trailers");
    let upgrade = contains_token(&headers, &CONNECTION, "upgrade")
        .then(|| headers.get(UPGRADE).cloned())
        .flatten()
        .filter(|protocol| !protocol.is_empty());
    if let Some(protocol) = &upgrade {
        let is_printable = |b: &u8| (b' '..=b'~').contains(b);
        if !protocol.as_bytes().iter().all(is_printable) {
            return Err(Error::new("client tried to switch to invalid protocol"));
        }
    }
    remove_hop_by_hop_headers(&mut headers);
    if accepts_trailers {
        headers.insert(TE, HeaderValue::from_static("trailers"));
    }
    if let Some(protocol) = upgrade {
        headers.insert(CONNECTION, HeaderValue::from_static("Upgrade"));
        headers.insert(UPGRADE, protocol);
    }

    // The body decides about the length.
    for name in [FORWARDED, CONTENT_LENGTH, AUTHORIZATION, COOKIE, CSRF_TOKEN] {
        headers.remove(name);
    }
    let peer = HeaderValue::try_from(peer.to_canonical().to_string());
    headers.insert(X_FORWARDED_FOR, peer.map_err(Error::from_display)?);
    headers.insert(X_FORWARDED_HOST, host.clone());
    headers.insert(X_FORWARDED_PROTO, HeaderValue::from_static("http"));

    headers.remove(HOST);
    if !host.is_empty() {
        headers.insert(HOST, host.clone());
    }
    // Go sends one at most.
    if let Some(user_agent) = headers.remove(USER_AGENT).filter(|value| !value.is_empty()) {
        headers.insert(USER_AGENT, user_agent);
    }
    Ok(headers)
}

/// Whether the list in a header has the token, in upper or lower case.
pub(crate) fn contains_token(headers: &HeaderMap, name: &HeaderName, token: &str) -> bool {
    let values = headers.get_all(name).iter();
    let mut tokens = values.flat_map(|value| value.as_bytes().split(|b| *b == b','));
    tokens.any(|part| part.trim_ascii().eq_ignore_ascii_case(token.as_bytes()))
}

fn remove_hop_by_hop_headers(headers: &mut HeaderMap) {
    let values = headers.get_all(CONNECTION).iter();
    let listed: Vec<HeaderName> = values
        .flat_map(|value| value.as_bytes().split(|b| *b == b','))
        .filter_map(|name| HeaderName::from_bytes(name.trim_ascii()).ok())
        .collect();
    for name in listed.iter().chain(&HOP_HEADERS) {
        headers.remove(name);
    }
}

/// Drops the parameters that Go cannot read, so that the upstream does not read them another way.
fn clean_query_params(query: &str) -> String {
    const MAX_PARAMS: usize = 10_000;
    let bytes = query.as_bytes();
    let is_hex = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_hexdigit);
    let is_clean = |(at, b): (usize, &u8)| match b {
        b';' => false,
        b'%' => is_hex(at + 1) && is_hex(at + 2),
        _ => true,
    };
    let params = bytes.iter().filter(|b| **b == b'&').count() + 1;
    if params <= MAX_PARAMS && bytes.iter().enumerate().all(is_clean) {
        return query.to_string();
    }
    let (values, _) = parse_query(bytes);
    query::encode(&values)
}

fn client_response(
    response: reqwest::Response,
    unanswered: Option<upload::Guard>,
) -> Result<Response> {
    // The connection cannot be handed over to the client.
    if response.status() == StatusCode::SWITCHING_PROTOCOLS {
        return Err(Error::new("switching protocols is not supported"));
    }
    let (parts, body) = axum::http::Response::<reqwest::Body>::from(response).into_parts();
    // The version and the text of the status are between the upstream and this server.
    let mut response = Response::new(match unanswered {
        Some(guard) => Body::new(upload::guarded(body, guard)),
        None => Body::new(body),
    });
    *response.status_mut() = parts.status;
    let mut headers = parts.headers;
    remove_hop_by_hop_headers(&mut headers);
    for name in headers_without_body(parts.status) {
        headers.remove(name);
    }
    *response.headers_mut() = headers;
    Ok(response)
}

/// `suppressedHeaders` of `net/http`: a server that sends them breaks its connection.
fn headers_without_body(status: StatusCode) -> &'static [HeaderName] {
    match status {
        StatusCode::NOT_MODIFIED => &[CONTENT_TYPE, CONTENT_LENGTH],
        StatusCode::NO_CONTENT => &[CONTENT_LENGTH],
        _ => &[],
    }
}

fn error_text(error: &reqwest::Error) -> String {
    let mut text = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        text.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    text
}

/// Whether `net/http` writes the length of an empty body.
fn expects_length(method: &Method) -> bool {
    [Method::POST, Method::PUT, Method::PATCH].contains(method)
}

/// The body for a client. Go ends one without a length as usual when the upstream breaks it off,
/// and cuts the connection only if the client can tell from the length.
pub fn relayed(body: Body, has_length: bool) -> Body {
    if has_length {
        return body;
    }
    Body::from_stream(body.into_data_stream().map_while(|chunk| match chunk {
        Ok(chunk) => Some(Ok::<Bytes, axum::Error>(chunk)),
        Err(_) => None,
    }))
}
