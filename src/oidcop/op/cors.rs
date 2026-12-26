//! rs/cors with the options that zitadel gives it.

use axum::http::header::{
    ACCESS_CONTROL_ALLOW_CREDENTIALS, ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS,
    ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_EXPOSE_HEADERS, ACCESS_CONTROL_REQUEST_HEADERS,
    ACCESS_CONTROL_REQUEST_METHOD, HeaderValue, ORIGIN, VARY,
};
use axum::http::{HeaderMap, HeaderName, Method, StatusCode};

use super::form::header;
use super::response::{self, Response};

const ALLOWED_METHODS: [&[u8]; 4] = [b"GET", b"HEAD", b"POST", b"OPTIONS"];

/// In the order in which a browser sends them.
const ALLOWED_HEADERS: [&[u8]; 6] = [
    b"accept",
    b"accept-language",
    b"authorization",
    b"content-type",
    b"origin",
    b"x-requested-with",
];

const MAX_EMPTY_NAMES: usize = 16;

const TRUE: HeaderValue = HeaderValue::from_static("true");
const EXPOSED_HEADERS: HeaderValue = HeaderValue::from_static("Location, Content-Length");
const VARY_ORIGIN: HeaderValue = HeaderValue::from_static("Origin");
const VARY_PREFLIGHT: HeaderValue = HeaderValue::from_static(
    "Origin, Access-Control-Request-Method, Access-Control-Request-Headers",
);

/// The response to a preflight request, which does not reach the handlers.
pub fn preflight(method: &Method, request: &HeaderMap) -> Option<Response> {
    let requested_method = header(request, &ACCESS_CONTROL_REQUEST_METHOD);
    if method != Method::OPTIONS || requested_method.is_empty() {
        return None;
    }
    let mut response = response::empty(StatusCode::NO_CONTENT);
    let headers = response.headers_mut();
    headers.insert(VARY, VARY_PREFLIGHT);
    if !header(request, &ORIGIN).is_empty()
        && ALLOWED_METHODS.contains(&requested_method)
        && are_headers_allowed(request)
    {
        copy(request, &ORIGIN, headers, ACCESS_CONTROL_ALLOW_ORIGIN);
        copy(
            request,
            &ACCESS_CONTROL_REQUEST_METHOD,
            headers,
            ACCESS_CONTROL_ALLOW_METHODS,
        );
        if !header(request, &ACCESS_CONTROL_REQUEST_HEADERS).is_empty() {
            copy(
                request,
                &ACCESS_CONTROL_REQUEST_HEADERS,
                headers,
                ACCESS_CONTROL_ALLOW_HEADERS,
            );
        }
        headers.insert(ACCESS_CONTROL_ALLOW_CREDENTIALS, TRUE);
    }
    Some(response)
}

/// The headers that every other response gets.
pub fn headers(method: &Method, request: &HeaderMap) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(VARY, VARY_ORIGIN);
    let is_allowed = ALLOWED_METHODS.contains(&method.as_str().as_bytes());
    if is_allowed && !header(request, &ORIGIN).is_empty() {
        copy(request, &ORIGIN, &mut headers, ACCESS_CONTROL_ALLOW_ORIGIN);
        headers.insert(ACCESS_CONTROL_EXPOSE_HEADERS, EXPOSED_HEADERS);
        headers.insert(ACCESS_CONTROL_ALLOW_CREDENTIALS, TRUE);
    }
    headers
}

fn copy(request: &HeaderMap, from: &HeaderName, headers: &mut HeaderMap, to: HeaderName) {
    for value in request.get_all(from) {
        headers.append(to.clone(), value.clone());
    }
}

/// Browsers send the names in lower case, sorted and unique. Anything else is not allowed.
fn are_headers_allowed(request: &HeaderMap) -> bool {
    let mut allowed = ALLOWED_HEADERS.iter();
    let mut empty_names = 0;
    let lines = request.get_all(ACCESS_CONTROL_REQUEST_HEADERS);
    for name in lines
        .iter()
        .flat_map(|line| line.as_bytes().split(|c| *c == b','))
    {
        let name = trim_one_blank(name);
        if name.is_empty() {
            empty_names += 1;
            if empty_names > MAX_EMPTY_NAMES {
                return false;
            }
        } else if !allowed.any(|allowed| *allowed == name) {
            return false;
        }
    }
    true
}

fn trim_one_blank(name: &[u8]) -> &[u8] {
    let name = match name {
        [b' ' | b'\t', rest @ ..] => rest,
        name => name,
    };
    match name {
        [rest @ .., b' ' | b'\t'] => rest,
        name => name,
    }
}
