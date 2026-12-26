//! `http.Error`, `http.Redirect` and the JSON of zitadel's `pkg/http`.

use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, HeaderValue, LOCATION, X_CONTENT_TYPE_OPTIONS};
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};

use super::url::Url;
use crate::gocompat::{GoValue, json};

pub type Response = axum::http::Response<Body>;

pub const HTML: HeaderValue = HeaderValue::from_static("text/html; charset=utf-8");
const TEXT: HeaderValue = HeaderValue::from_static("text/plain; charset=utf-8");
const JSON: HeaderValue = HeaderValue::from_static("application/json");
const NO_SNIFF: HeaderValue = HeaderValue::from_static("nosniff");

pub fn empty(status: StatusCode) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = status;
    response
}

pub fn text_error(status: StatusCode, text: &str) -> Response {
    let mut response = Response::new(Body::from(format!("{text}\n")));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, TEXT);
    headers.insert(X_CONTENT_TYPE_OPTIONS, NO_SNIFF);
    response
}

/// `None` gives an empty body.
pub fn json(status: StatusCode, value: Option<&dyn GoValue>) -> Response {
    let mut body = Vec::new();
    if let Some(value) = value {
        match json::to_vec(value) {
            Ok(json) => body = json,
            Err(error) => {
                return text_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string());
            }
        }
        body.push(b'\n');
    }
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    response.headers_mut().insert(CONTENT_TYPE, JSON);
    response
}

/// `http.Redirect` with the status 302.
pub fn redirect(request: &Parts, url: &str) -> Response {
    redirect_with_status(request, StatusCode::FOUND, url)
}

/// `http.Redirect`.
pub fn redirect_with_status(request: &Parts, status: StatusCode, url: &str) -> Response {
    let path = request.uri.path().as_bytes();
    match Url::parse(url) {
        Ok(parsed) if parsed.scheme.is_empty() && !parsed.has_host() => {
            let url = make_absolute(path, url.as_bytes());
            redirect_to(&request.method, status, &url)
        }
        _ => redirect_to(&request.method, status, url.as_bytes()),
    }
}

/// The part of `http.Redirect` after [`make_absolute`].
pub fn redirect_to(method: &Method, status: StatusCode, url: &[u8]) -> Response {
    let mut response = empty(status);
    if method == Method::GET {
        let status_text = status.canonical_reason().unwrap_or_default();
        let link = [b"<a href=\"", &escape_html(url)[..], b"\">"].concat();
        let body = [&link[..], status_text.as_bytes(), b"</a>.\n\n"].concat();
        *response.body_mut() = Body::from(body);
    }
    let headers = response.headers_mut();
    if method == Method::GET || method == Method::HEAD {
        headers.insert(CONTENT_TYPE, HTML);
    }
    headers.insert(LOCATION, location(url));
    response
}

/// Go resolves a relative URL itself instead of leaving that to the client.
pub fn make_absolute(request_path: &[u8], url: &[u8]) -> Vec<u8> {
    let url = if url.starts_with(b"/") {
        url.to_vec()
    } else {
        let directory = request_path.iter().rposition(|c| *c == b'/');
        [&request_path[..directory.map_or(0, |i| i + 1)], url].concat()
    };
    let query = url.iter().position(|c| *c == b'?').unwrap_or(url.len());
    let (path, query) = url.split_at(query);
    let mut cleaned = clean_path(path);
    if path.ends_with(b"/") && !cleaned.ends_with(b"/") {
        cleaned.push(b'/');
    }
    cleaned.extend(query);
    cleaned
}

/// `path.Clean`.
pub fn clean_path(path: &[u8]) -> Vec<u8> {
    let is_absolute = path.starts_with(b"/");
    let mut segments: Vec<&[u8]> = Vec::new();
    for segment in path.split(|c| *c == b'/') {
        match segment {
            b"" | b"." => {}
            b".." if segments.last().is_some_and(|last| *last != b"..") => {
                segments.pop();
            }
            b".." if is_absolute => {}
            segment => segments.push(segment),
        }
    }
    let cleaned = segments.join(&b'/');
    match (is_absolute, cleaned.is_empty()) {
        (true, _) => [b"/", &cleaned[..]].concat(),
        (false, true) => b".".to_vec(),
        (false, false) => cleaned,
    }
}

fn location(url: &[u8]) -> HeaderValue {
    let mut out = String::with_capacity(url.len());
    for &c in url {
        match c {
            0x80.. => out.push_str(&format!("%{c:x}")),
            c if c.is_ascii_control() => out.push(' '),
            c => out.push(char::from(c)),
        }
    }
    HeaderValue::try_from(out).unwrap_or(HeaderValue::from_static(""))
}

fn escape_html(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &c in text {
        match c {
            b'&' => out.extend(b"&amp;"),
            b'<' => out.extend(b"&lt;"),
            b'>' => out.extend(b"&gt;"),
            b'"' => out.extend(b"&#34;"),
            b'\'' => out.extend(b"&#39;"),
            c => out.push(c),
        }
    }
    out
}
