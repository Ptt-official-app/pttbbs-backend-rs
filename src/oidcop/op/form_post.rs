//! The page that posts a response to the client, as `html/template` writes it.

use axum::body::Body;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderValue};

use super::response::{HTML, Response};
use crate::gocompat::binding::Values;

/// In the order of the template, with the end of each tag.
const INPUTS: [(&str, &str); 6] = [
    ("state", "\"/>"),
    ("code", "\" />"),
    ("id_token", "\"/>"),
    ("access_token", "\" />"),
    ("token_type", "\" />"),
    ("expires_in", "\" />"),
];

const START: &str = r#"<!doctype html>
<html>
<head><meta charset="UTF-8" /></head>
<body onload="javascript:document.forms[0].submit()">
<form method="post" action=""#;

const END: &str = "</form>\n</body>\n</html>";

/// What `html/template` writes instead of a URL with a scheme that can run scripts.
const UNSAFE_URL: &str = "#ZgotmplZ";

pub fn response(redirect_uri: &str, params: &Values) -> Response {
    let mut page = START.to_string();
    page.push_str(&action(redirect_uri));
    page.push_str("\">\n");
    for (name, end) in INPUTS {
        if let Some(value) = params.get(name).and_then(|values| values.first()) {
            page.push_str(&format!("<input type=\"hidden\" name=\"{name}\" value=\""));
            page.push_str(&escape_attribute(value));
            page.push_str(end);
        }
        page.push('\n');
    }
    page.push_str(END);

    let mut response = Response::new(Body::from(page));
    let headers = response.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(CONTENT_TYPE, HTML);
    response
}

fn action(uri: &str) -> String {
    let has_safe_scheme = match uri.split_once(':') {
        Some((scheme, _)) if !scheme.contains('/') => {
            ["http", "https", "mailto"].contains(&scheme.to_ascii_lowercase().as_str())
        }
        _ => true,
    };
    if has_safe_scheme {
        escape_attribute(&normalize_url(uri))
    } else {
        UNSAFE_URL.to_string()
    }
}

/// `urlNormalizer`: escapes what may not be in a URL and keeps the rest.
fn normalize_url(uri: &str) -> String {
    const KEPT: &[u8] = b"!#$&*+,/:;=?@[]-._~";
    let bytes = uri.as_bytes();
    let mut out = String::with_capacity(uri.len());
    for (i, &c) in bytes.iter().enumerate() {
        let is_escape = || {
            bytes
                .get(i + 1..i + 3)
                .is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit))
        };
        if c.is_ascii_alphanumeric() || KEPT.contains(&c) || c == b'%' && is_escape() {
            out.push(char::from(c));
        } else {
            out.push_str(&format!("%{c:02x}"));
        }
    }
    out
}

fn escape_attribute(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\0' => out.push('\u{FFFD}'),
            '"' => out.push_str("&#34;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '+' => out.push_str("&#43;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}
