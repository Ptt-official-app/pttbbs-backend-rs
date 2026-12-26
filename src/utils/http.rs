#[cfg(test)]
use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use axum::http::header::{AUTHORIZATION, COOKIE};
use reqwest::Method;
use serde_json::Value;
use tokio::time::timeout_at;

#[cfg(test)]
use super::backend::replacement;
use super::client::{CONTEXT_DEADLINE_EXCEEDED, Request, body_error};
use super::types::HttpErrResult;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::gostring::decode_utf8;
use crate::gocompat::{GoValue, json, query};
use crate::metrics::{observe_go_pttbbs, route_label};
use crate::types::{ACCESS_TOKEN_NAME, EXPIRE_HTTP_REQUEST_TS, GO_PTTBBS_PREFIX};

const MAX_COOKIES: usize = 3000;

/// The params of a request without any, Go's `nil`.
pub const NO_PARAMS: Value = Value::Null;

/// What the calls to go-pttbbs and Lemmy need of a client's request, from Go's `gin.Context`.
#[derive(Debug, Clone, Default)]
pub struct RequestContext {
    /// `c.ClientIP()`.
    pub client_ip: String,
    pub headers: HeaderMap,
    /// `c.FullPath()`, for the metrics.
    pub route: String,
}

/// Sends `post_data` as JSON to `url`, which is a route of go-pttbbs or an absolute URL. `c` is the
/// request that needs the answer, or `None` in cron and queue. Returns the status for the client.
pub async fn backend_post<P, R>(
    c: Option<&RequestContext>,
    url: &str,
    post_data: &P,
    headers: BTreeMap<String, String>,
) -> (isize, Result<R>)
where
    P: GoValue + 'static,
    R: GoValue + Default + Send + 'static,
{
    let (status_code, result) = backend_post_nullable(c, url, post_data, headers).await;
    (status_code, result.map(not_null))
}

/// Like [`backend_post`], for a caller that does not look at the result: it may be `null`.
pub async fn backend_post_nullable<P, R>(
    c: Option<&RequestContext>,
    url: &str,
    post_data: &P,
    headers: BTreeMap<String, String>,
) -> (isize, Result<Option<R>>)
where
    P: GoValue + 'static,
    R: GoValue + Default + Send + 'static,
{
    #[cfg(test)]
    if let Some(backend) = replacement() {
        return call_replacement(&*backend, url, post_data);
    }
    let body = match json::to_vec(post_data) {
        Ok(body) => body,
        Err(e) => return (500, Err(e)),
    };
    let url = with_go_pttbbs_prefix(url);
    process(c, Method::POST, &url, Some(body), headers).await
}

/// Like [`backend_post`], with `params` as the query string.
pub async fn backend_get<P, R>(
    c: Option<&RequestContext>,
    url: &str,
    params: &P,
    headers: BTreeMap<String, String>,
) -> (isize, Result<R>)
where
    P: GoValue + 'static,
    R: GoValue + Default + Send + 'static,
{
    #[cfg(test)]
    if let Some(backend) = replacement() {
        let (status_code, result) = call_replacement(&*backend, url, params);
        return (status_code, result.map(not_null));
    }
    let query = query::encode(&query::values(params));
    let url = format!("{}?{query}", with_go_pttbbs_prefix(url));
    let (status_code, result) = process(c, Method::GET, &url, None, headers).await;
    (status_code, result.map(not_null))
}

#[cfg(test)]
fn call_replacement<R: 'static>(
    backend: &dyn super::Backend,
    url: &str,
    params: &dyn Any,
) -> (isize, Result<Option<R>>) {
    let mut result: Option<R> = None;
    let (status_code, error) = backend.call(url, params, &mut result);
    (status_code, error.map(|()| result))
}

async fn process<R: GoValue + Default + Send>(
    c: Option<&RequestContext>,
    method: Method,
    url: &str,
    body: Option<Vec<u8>>,
    mut headers: BTreeMap<String, String>,
) -> (isize, Result<Option<R>>) {
    http_update_headers(&mut headers, c);
    let request = match Request::new(method, url, body) {
        Ok(request) => request,
        Err(e) => return (500, Err(e)),
    };
    let mut result: Option<R> = None;
    let route = route_label(c.map(|c| c.route.as_str()));
    let (status_code, error) = http_process(&request, &headers, &mut result, route).await;
    (status_code, error.map(|()| result))
}

/// The callers need a value, and `null` is not one.
fn not_null<R>(result: Option<R>) -> R {
    result.unwrap_or_else(|| panic!("the backend answered null"))
}

fn http_update_headers(headers: &mut BTreeMap<String, String>, c: Option<&RequestContext>) {
    let mut set = |name: &str, value: &str| headers.insert(name.to_string(), value.to_string());
    set("Content-Type", "application/json");
    // Go also sets Host here, but its client drops it.
    let Some(c) = c else {
        set("X-Forwarded-For", "127.0.0.1");
        return;
    };
    set("X-Forwarded-For", &c.client_ip);

    let mut authorization = authorization_header(c);
    if authorization.is_empty() {
        let access_token = get_cookie(c, &ACCESS_TOKEN_NAME.get());
        if !access_token.is_empty() {
            authorization = format!("Bearer {access_token}");
        }
    }
    if !authorization.is_empty() {
        set("Authorization", &authorization);
    }
}

/// Counts the call when it ends, also when it is dropped.
struct Observation<'a> {
    route: &'a str,
    method: &'a Method,
    /// Stays 0 if no response is received.
    status_code: isize,
    start: Instant,
}

impl Drop for Observation<'_> {
    fn drop(&mut self) {
        let duration = self.start.elapsed();
        observe_go_pttbbs(self.route, self.method.as_str(), self.status_code, duration);
    }
}

/// `route` is the route template of the incoming request, for metrics.
pub(super) async fn http_process(
    request: &Request,
    headers: &BTreeMap<String, String>,
    result: &mut (dyn GoValue + Send),
    route: &str,
) -> (isize, Result<()>) {
    let mut observation = Observation {
        route,
        method: &request.method,
        status_code: 0,
        start: Instant::now(),
    };
    let (status_code, body) = match send(request, headers, &mut observation.status_code).await {
        Ok(response) => response,
        Err(failure) => return failure,
    };

    if status_code != 200 {
        let mut error_result = HttpErrResult::default();
        let message = match json::from_slice(&body, &mut error_result) {
            Ok(()) => error_result.msg,
            Err(_) => decode_utf8(&body),
        };
        return (status_code, Err(Error::from_display(message)));
    }
    match json::from_slice(&body, result) {
        Ok(()) => (200, Ok(())),
        Err(e) => (501, Err(Error::from_display(e))),
    }
}

/// `http.DefaultClient` with a GET for a page of another site, within `EXPIRE_HTTP_REQUEST_TS`. The
/// status is that of the page, or 0 without an answer.
pub async fn get_page(url: &str) -> (isize, Result<Vec<u8>>) {
    let request = match Request::new(Method::GET, url, None) {
        Ok(request) => request,
        Err(e) => return (0, Err(e)),
    };
    let mut status_code = 0;
    match send(&request, &BTreeMap::new(), &mut status_code).await {
        Ok((status_code, body)) => (status_code, Ok(body)),
        Err((_, error)) => (status_code, error.map(|()| Vec::new())),
    }
}

/// The status and the whole body, both within `EXPIRE_HTTP_REQUEST_TS`.
async fn send(
    request: &Request,
    headers: &BTreeMap<String, String>,
    received_status: &mut isize,
) -> std::result::Result<(isize, Vec<u8>), (isize, Result<()>)> {
    let seconds = u64::try_from(EXPIRE_HTTP_REQUEST_TS.get()).unwrap_or_default();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(seconds);

    let response = timeout_at(deadline, request.send(headers))
        .await
        .unwrap_or_else(|_| Err(request.error(CONTEXT_DEADLINE_EXCEEDED)))
        .map_err(|e| (500, Err(e)))?;
    let status_code = response.status().as_u16() as isize;
    *received_status = status_code;

    match timeout_at(deadline, response.bytes()).await {
        Ok(Ok(body)) => Ok((status_code, body.to_vec())),
        Ok(Err(e)) => Err((501, Err(body_error(&e)))),
        Err(_) => Err((501, Err(Error::new(CONTEXT_DEADLINE_EXCEEDED)))),
    }
}

fn with_go_pttbbs_prefix(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        return url.to_string();
    }
    GO_PTTBBS_PREFIX.get() + url
}

/// Replaces the `:name` segments of a route. A name that is not in the map becomes empty.
pub fn merge_url(url_map: &HashMap<&str, String>, url: &str) -> String {
    let segments = url.split('/').map(|segment| {
        let Some(name) = segment.strip_prefix(':') else {
            return segment;
        };
        url_map.get(name).map_or("", String::as_str)
    });
    segments.collect::<Vec<_>>().join("/")
}

/// The value as the client sent it, without unescaping, or an empty string.
pub fn get_cookie(c: &RequestContext, name: &str) -> String {
    let lines = c.headers.get_all(COOKIE).iter();
    let lines: Vec<&[u8]> = lines.map(|line| line.as_bytes()).collect();
    let count: usize = lines
        .iter()
        .map(|line| line.iter().filter(|b| **b == b';').count() + 1)
        .sum();
    if count > MAX_COOKIES {
        return String::new();
    }
    lines
        .iter()
        .flat_map(|line| line.split(|b| *b == b';'))
        .find_map(|part| cookie_value(trim(part), name))
        .unwrap_or_default()
}

fn cookie_value(part: &[u8], name: &str) -> Option<String> {
    let name_end = part.iter().position(|b| *b == b'=').unwrap_or(part.len());
    if name.is_empty() || trim(&part[..name_end]) != name.as_bytes() {
        return None;
    }
    let mut value = part.get(name_end + 1..).unwrap_or_default();
    if let [b'"', quoted @ .., b'"'] = value {
        value = quoted;
    }
    let is_valid = |b: &u8| (b' '..0x7f).contains(b) && !b"\";\\".contains(b);
    if !value.iter().all(is_valid) {
        return None;
    }
    String::from_utf8(value.to_vec()).ok()
}

fn trim(text: &[u8]) -> &[u8] {
    let is_space = |b: &u8| b" \t\r\n".contains(b);
    let start = text.iter().position(|b| !is_space(b));
    let end = text.iter().rposition(|b| !is_space(b));
    match (start, end) {
        (Some(start), Some(end)) => &text[start..=end],
        _ => &[],
    }
}

/// `c.GetHeader("Authorization")`.
fn authorization_header(c: &RequestContext) -> String {
    let value = c.headers.get(AUTHORIZATION);
    value.map_or_else(String::new, |value| decode_utf8(value.as_bytes()))
}

/// The bearer token of the request, or else the access token of the cookie.
pub fn get_access_token(c: &RequestContext) -> String {
    let authorization = authorization_header(c);
    if authorization.is_empty() {
        return get_cookie(c, &ACCESS_TOKEN_NAME.get());
    }
    let parts: Vec<&str> = authorization.splitn(3, ' ').collect();
    match parts[..] {
        ["Bearer", token] => token.to_string(),
        _ => String::new(),
    }
}
