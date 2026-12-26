//! What Go's `net/url` and `net/http` make of a URL. Its rules for escaping differ from those of
//! browsers, which reqwest follows.

use crate::gocompat::error::{Error, Result};
use crate::gocompat::strconv::quote;

const PATH_CHARACTERS: &[u8] = b"$&+,-./:;=@_~";
/// Allowed when the path is already escaped, but not produced by escaping.
const ONLY_IN_ESCAPED_PATHS: &[u8] = b"!'()*[]%";
const FRAGMENT_CHARACTERS: &[u8] = b"!$&()*+,-./:;=?@_~";

/// The parts of an absolute URL, as Go sends them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GoUrl {
    /// `http://host:port`.
    origin: String,
    /// Path and query.
    target: String,
    /// `URL.String()`, with the password hidden, as in the errors of `http.Client`.
    display: String,
}

impl GoUrl {
    /// `url.Parse`.
    pub(crate) fn parse(raw: &str) -> Result<Self> {
        let parse_error = |url: &str, reason: &str| {
            Error::from_display(format!("parse {}: {reason}", quote(url)))
        };
        let (url, fragment) = raw.split_once('#').unwrap_or((raw, ""));
        if url.bytes().any(|b| b < b' ' || b == 0x7f) {
            return Err(parse_error(
                url,
                "net/url: invalid control character in URL",
            ));
        }
        let (before_query, query) = match url.split_once('?') {
            Some((before_query, query)) => (before_query, format!("?{query}")),
            None => (url, String::new()),
        };
        let path_start = before_query
            .find("://")
            .map(|scheme_end| scheme_end + "://".len())
            .and_then(|start| Some(start + before_query[start..].find('/')?))
            .unwrap_or(before_query.len());
        let (origin, path) = before_query.split_at(path_start);
        let path = escaped_path(path).map_err(|reason| parse_error(url, &reason))?;
        let mut fragment =
            escaped(fragment, FRAGMENT_CHARACTERS).map_err(|reason| parse_error(raw, &reason))?;
        if !fragment.is_empty() {
            fragment.insert(0, '#');
        }
        let slash = if path.is_empty() { "/" } else { "" };
        Ok(GoUrl {
            origin: origin.to_string(),
            target: format!("{slash}{path}{query}"),
            display: format!("{}{path}{query}{fragment}", hide_password(origin)),
        })
    }

    pub(super) fn display(&self) -> &str {
        &self.display
    }

    /// The same URL for reqwest, or an error if reqwest would change it: the request has to reach
    /// the route that the caller named.
    pub(crate) fn to_reqwest(&self) -> Result<reqwest::Url> {
        let url = reqwest::Url::parse(&format!("{}{}", self.origin, self.target))
            .map_err(Error::from_display)?;
        let query = url.query().map(|query| format!("?{query}"));
        if format!("{}{}", url.path(), query.unwrap_or_default()) != self.target {
            return Err(Error::new("unsupported path or query in URL"));
        }
        Ok(url)
    }
}

/// `URL.EscapedPath`.
pub(crate) fn escaped_path(path: &str) -> std::result::Result<String, String> {
    escaped(path, PATH_CHARACTERS)
}

/// `URL.EscapedPath` and `URL.EscapedFragment`: `text` itself when it is a valid escaping, otherwise
/// the escaped form of what it stands for. Fails on a `%` that does not start an escape.
fn escaped(text: &str, characters: &[u8]) -> std::result::Result<String, String> {
    let unescaped = unescape(text)?;
    let is_allowed = |b: u8| b.is_ascii_alphanumeric() || characters.contains(&b);
    if text
        .bytes()
        .all(|b| is_allowed(b) || ONLY_IN_ESCAPED_PATHS.contains(&b))
    {
        return Ok(text.to_string());
    }
    Ok(escape(&unescaped, characters))
}

fn escape(text: &[u8], characters: &[u8]) -> String {
    let mut out = String::with_capacity(text.len());
    for &b in text {
        if b.is_ascii_alphanumeric() || characters.contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `URL.EscapedPath` for a path that has been changed.
pub(crate) fn escape_path(path: &[u8]) -> String {
    escape(path, PATH_CHARACTERS)
}

/// `url.PathUnescape`, with the text of the error.
pub(crate) fn unescape(text: &str) -> std::result::Result<Vec<u8>, String> {
    let bytes = text.as_bytes();
    let hex = |i: usize| char::from(*bytes.get(i)?).to_digit(16);
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        let (Some(high), Some(low)) = (hex(i + 1), hex(i + 2)) else {
            let end = bytes.len().min(i + 3);
            let escape = String::from_utf8_lossy(&bytes[i..end]);
            return Err(format!("invalid URL escape {}", quote(&escape)));
        };
        out.push((high * 16 + low) as u8);
        i += 3;
    }
    Ok(out)
}

fn hide_password(origin: &str) -> String {
    let Some((credentials, host)) = origin.rsplit_once('@') else {
        return origin.to_string();
    };
    let user_start = credentials.find("://").map_or(0, |i| i + "://".len());
    match credentials[user_start..].split_once(':') {
        Some((user, _)) => format!("{}{user}:***@{host}", &credentials[..user_start]),
        None => origin.to_string(),
    }
}
