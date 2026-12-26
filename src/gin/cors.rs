//! `gin-contrib/cors` with the settings of `initGinCORS`.

use std::sync::LazyLock;

use axum::http::header::{
    ACCESS_CONTROL_ALLOW_CREDENTIALS, ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS,
    ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_MAX_AGE, HeaderValue, ORIGIN, VARY,
};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, StatusCode};
use regex::Regex;

use super::engine::host;

const ALLOW_METHODS: HeaderValue = HeaderValue::from_static("GET,POST,OPTIONS");
const ALLOW_HEADERS: HeaderValue =
    HeaderValue::from_static("X-Csrftoken,Content-Type,Authorization,Content-Length,Origin");
/// A day.
const MAX_AGE: HeaderValue = HeaderValue::from_static("86400");
const ALL_ORIGINS: HeaderValue = HeaderValue::from_static("*");

const SCHEMAS: [&str; 2] = ["http://", "https://"];

/// An allowed origin that is written as `/.../` is a regular expression.
static REGEX_ORIGIN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^/(.+)/[gimuy]?$").expect("the expression is a constant"));

#[derive(Debug, Clone)]
enum Origin {
    Text(String),
    Matching(Result<Regex, regex::Error>),
}

/// Which other sites may read the answers.
#[derive(Debug, Clone)]
pub struct Cors {
    /// `None` allows all origins.
    allowed: Option<Vec<Origin>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// The handler answers, with these headers.
    Continue(HeaderMap),
    Answer(StatusCode, HeaderMap),
}

impl Cors {
    /// Panics if an origin is not usable, which stops the start.
    pub fn new(allow_origins: &[String]) -> Self {
        // An empty list allows all origins, as documented in the config template.
        if allow_origins.is_empty() || allow_origins == ["*"] {
            return Cors { allowed: None };
        }
        let is_usable = |origin: &String| origin.contains('*') || has_schema(origin);
        if !allow_origins.iter().all(is_usable) {
            let schemas = SCHEMAS.join(",");
            panic!("bad origin: origins must contain '*' or include {schemas}");
        }
        if allow_origins.iter().any(|origin| origin == "*") {
            return Cors { allowed: None };
        }
        let origins = allow_origins.iter().map(|origin| {
            let origin = origin.trim().to_lowercase();
            match REGEX_ORIGIN.captures(&origin) {
                Some(captures) => Origin::Matching(Regex::new(&captures[1])),
                None => Origin::Text(origin),
            }
        });
        Cors {
            allowed: Some(origins.collect()),
        }
    }

    pub fn decide(&self, request: &Parts) -> Decision {
        let Some(origin) = request.headers.get(ORIGIN).filter(|o| !o.is_empty()) else {
            return Decision::Continue(HeaderMap::new());
        };
        if is_same_origin(origin, host(request)) {
            return Decision::Continue(HeaderMap::new());
        }
        if !self.allows(origin) {
            return Decision::Answer(StatusCode::FORBIDDEN, HeaderMap::new());
        }

        let mut headers = HeaderMap::new();
        headers.insert(
            ACCESS_CONTROL_ALLOW_CREDENTIALS,
            HeaderValue::from_static("true"),
        );
        let is_for_all = self.allowed.is_none();
        let allowed = if is_for_all { &ALL_ORIGINS } else { origin };
        headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, allowed.clone());
        if !is_for_all {
            headers.append(VARY, HeaderValue::from_static("Origin"));
        }
        if request.method != Method::OPTIONS {
            return Decision::Continue(headers);
        }

        headers.insert(ACCESS_CONTROL_ALLOW_METHODS, ALLOW_METHODS);
        headers.insert(ACCESS_CONTROL_ALLOW_HEADERS, ALLOW_HEADERS);
        headers.insert(ACCESS_CONTROL_MAX_AGE, MAX_AGE);
        if !is_for_all {
            for name in [
                "Access-Control-Request-Method",
                "Access-Control-Request-Headers",
            ] {
                headers.append(VARY, HeaderValue::from_static(name));
            }
        }
        Decision::Answer(StatusCode::NO_CONTENT, headers)
    }

    fn allows(&self, origin: &HeaderValue) -> bool {
        let Some(allowed) = &self.allowed else {
            return true;
        };
        let origin = String::from_utf8_lossy(origin.as_bytes());
        allowed.iter().any(|allowed| match allowed {
            Origin::Text(text) => *text == origin,
            // Go compiles the expression for every request, and fails only then.
            Origin::Matching(Err(e)) => panic!("unable to compile an origin of ALLOW_ORIGINS: {e}"),
            Origin::Matching(Ok(regex)) => regex.is_match(&origin),
        })
    }
}

fn has_schema(origin: &str) -> bool {
    let normalized = REGEX_ORIGIN.captures(origin).map(|captures| {
        let inside = captures[1].replacen('?', "", 1);
        inside.strip_prefix('^').unwrap_or(&inside).to_string()
    });
    let origin = normalized.as_deref().unwrap_or(origin);
    SCHEMAS.iter().any(|schema| origin.starts_with(schema))
}

/// Some browsers name the origin of a request to the site itself, too.
fn is_same_origin(origin: &HeaderValue, host: &[u8]) -> bool {
    let mut schemas = SCHEMAS.iter();
    schemas.any(|schema| origin.as_bytes().strip_prefix(schema.as_bytes()) == Some(host))
}
