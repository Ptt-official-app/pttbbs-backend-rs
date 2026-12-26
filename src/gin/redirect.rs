//! `redirectTrailingSlash` of gin.

use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;

use crate::oidcop::op::response::{clean_path, make_absolute, redirect_to};
use crate::utils::url::escape_path;

const X_FORWARDED_PREFIX: &str = "x-forwarded-prefix";

/// The answer for a path that only matches with a slash at its end, or without it. `path` is the
/// unescaped one.
pub fn redirect_trailing_slash(request: &Parts, path: &[u8]) -> Response {
    let path = other_path(request, path);
    let mut url = Vec::new();
    if let (Some(scheme), Some(authority)) = (request.uri.scheme_str(), request.uri.authority()) {
        url = format!("{scheme}://{authority}").into_bytes();
        if !path.starts_with(b"/") {
            url.push(b'/');
        }
    }
    let has_host = !url.is_empty() || path.starts_with(b"//") && !path.starts_with(b"///");
    let escaped_path = escape_path(&path).into_bytes();
    url.extend(&escaped_path);
    if let Some(query) = request.uri.query() {
        url.push(b'?');
        url.extend(query.as_bytes());
    }
    if !has_host {
        url = make_absolute(&escaped_path, &url);
    }
    let status = if request.method == Method::GET {
        StatusCode::MOVED_PERMANENTLY
    } else {
        StatusCode::TEMPORARY_REDIRECT
    };
    redirect_to(&request.method, status, &url)
}

fn other_path(request: &Parts, path: &[u8]) -> Vec<u8> {
    let prefix = request.headers.get(X_FORWARDED_PREFIX);
    let prefix = clean_path(prefix.map_or(b"", |prefix| prefix.as_bytes()));
    let mut path = path.to_vec();
    if prefix != b"." {
        path = [&sanitize(&prefix)[..], b"/", &path].concat();
    }
    if path.len() > 1 && path.ends_with(b"/") {
        path.pop();
    } else {
        path.push(b'/');
    }
    path
}

fn sanitize(prefix: &[u8]) -> Vec<u8> {
    let mut sanitized = Vec::with_capacity(prefix.len());
    for &c in prefix {
        let is_repeated = c == b'/' && sanitized.last() == Some(&b'/');
        if (c.is_ascii_alphanumeric() || b"/-".contains(&c)) && !is_repeated {
            sanitized.push(c);
        }
    }
    sanitized
}
