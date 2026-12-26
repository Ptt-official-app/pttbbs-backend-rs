//! `ParseForm`, `FormValue` and `BasicAuth` of Go's `net/http`.

use std::pin::Pin;

use axum::body::{Body, Bytes, HttpBody};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderName, Method, Request};

use super::{media_type, multipart};
use crate::gocompat::base64::Encoding;
use crate::gocompat::binding::{Values, parse_query, query_unescape};
use crate::gocompat::error::{Error, Result};

const MAX_FORM_SIZE: usize = 10 << 20;

/// What Go keeps of a multipart body in memory. It writes larger files to the disk.
const MAX_MULTIPART_SIZE: usize = 42 << 20;

const FORM: &str = "application/x-www-form-urlencoded";
const MULTIPART: &str = "multipart/form-data";

/// A request with its body, if that is a form. Like Go, other bodies are not read.
pub struct FormRequest {
    pub parts: Parts,
    body: Result<Bytes>,
}

/// `r.Form`: the values of the body come before those of the query.
#[derive(Debug, Default)]
pub struct Form {
    pub values: Values,
    /// The error of `ParseForm`. What could be parsed is in the values all the same.
    pub error: Option<Error>,
}

impl Form {
    /// `r.Form.Get(name)`.
    pub fn get(&self, name: &str) -> &str {
        let first = self.values.get(name).and_then(|items| items.first());
        first.map_or("", String::as_str)
    }
}

impl FormRequest {
    pub async fn read(request: Request<Body>) -> Self {
        let (parts, body) = request.into_parts();
        let media_type = content_type(&parts.headers).map(|(media_type, _)| media_type);
        let limit = match media_type.as_deref() {
            Ok(FORM) if has_form_body(&parts.method) => MAX_FORM_SIZE,
            Ok(MULTIPART) => MAX_MULTIPART_SIZE,
            _ => 0,
        };
        let body = if limit == 0 {
            Ok(Bytes::new())
        } else {
            read_past(body, limit).await
        };
        FormRequest { parts, body }
    }

    /// The request for the next handler, after a middleware has looked at the form.
    ///
    /// Check [`Form::error`] of [`FormRequest::parse`] first, and answer the request yourself if it
    /// is set. This drops the error of a body that could not be read, so the next handler would
    /// take it for an empty one, and it passes on a body over the limit cut off.
    ///
    /// `parse` only reports this for URL encoded forms. A multipart body has no error there, and
    /// other bodies are not read and are empty here.
    pub fn into_request(self) -> Request<Body> {
        Request::from_parts(self.parts, Body::from(self.body.unwrap_or_default()))
    }

    /// `r.ParseForm()`. It does not look into multipart bodies.
    pub fn parse(&self) -> Form {
        let (mut values, body_error) = if has_form_body(&self.parts.method) {
            self.parse_body()
        } else {
            Default::default()
        };
        let query = self.parts.uri.query().unwrap_or_default();
        let (query, query_error) = parse_query(query.as_bytes());
        for (key, items) in query {
            values.entry(key).or_default().extend(items);
        }
        Form {
            values,
            error: body_error.or(query_error.map(Error::from_display)),
        }
    }

    fn parse_body(&self) -> (Values, Option<Error>) {
        let fail = |error| (Values::default(), Some(error));
        let (media_type, params) = match content_type(&self.parts.headers) {
            Ok(content_type) => content_type,
            Err(error) => return fail(error),
        };
        let params_error = media_type::parse_params(params, &mut []).err();
        if media_type != FORM {
            return (Values::default(), params_error);
        }
        match &self.body {
            Err(error) => fail(error.clone()),
            Ok(body) if body.len() > MAX_FORM_SIZE => fail(Error::new("http: POST too large")),
            Ok(body) => {
                let (values, error) = parse_query(body);
                (values, params_error.or(error.map(Error::from_display)))
            }
        }
    }

    /// `r.Form` after `r.FormValue`, which also reads multipart bodies and ignores every error.
    /// The values of the query come first when the body is multipart.
    pub fn parse_with_multipart(&self) -> Form {
        let mut form = self.parse();
        form.error = None;
        for (name, value) in self.multipart_values().unwrap_or_default() {
            form.values.entry(name).or_default().push(value);
        }
        form
    }

    /// `r.Form` after `binding.Form` of gin, which also reads multipart bodies and reports every
    /// error.
    pub fn parse_strictly(&self) -> Result<Values> {
        let form = self.parse();
        if let Some(error) = form.error {
            return Err(error);
        }
        let mut values = form.values;
        let Some(boundary) = self.multipart_boundary() else {
            return Ok(values);
        };
        let boundary = boundary?;
        let body = self.body.as_ref().map_err(Error::clone)?;
        if body.len() > MAX_MULTIPART_SIZE {
            return Err(Error::new("multipart: message too large"));
        }
        for (name, value) in multipart::read_values(body, &boundary)? {
            values.entry(name).or_default().push(value);
        }
        Ok(values)
    }

    /// `None` if the body is no multipart form.
    fn multipart_boundary(&self) -> Option<Result<Vec<u8>>> {
        let (media_type, params) = content_type(&self.parts.headers).ok()?;
        if media_type != MULTIPART {
            return None;
        }
        let mut boundary = [media_type::Param::new("boundary")];
        media_type::parse_params(params, &mut boundary).ok()?;
        let [boundary] = boundary;
        Some(
            boundary
                .value
                .ok_or(Error::new("no multipart boundary param in Content-Type")),
        )
    }

    fn multipart_values(&self) -> Option<Vec<(String, String)>> {
        let boundary = self.multipart_boundary()?.ok()?;
        let body = self.body.as_ref().ok()?;
        if body.len() > MAX_MULTIPART_SIZE {
            return None;
        }
        multipart::read_values(body, &boundary).ok()
    }

    pub fn header(&self, name: &HeaderName) -> &[u8] {
        header(&self.parts.headers, name)
    }

    /// The ID and the secret of a client in the Basic scheme, both form encoded. The error is
    /// that of a value that is not. A header without valid credentials counts as none.
    pub fn basic_auth(&self) -> std::result::Result<Option<(String, String)>, String> {
        const SCHEME: &[u8] = b"Basic ";
        let credentials = self
            .header(&AUTHORIZATION)
            .split_at_checked(SCHEME.len())
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case(SCHEME))
            .and_then(|(_, encoded)| Encoding::Std.decode(encoded).ok());
        let Some(credentials) = credentials else {
            return Ok(None);
        };
        let Some(colon) = credentials.iter().position(|c| *c == b':') else {
            return Ok(None);
        };
        let id = query_unescape(&credentials[..colon])?;
        let secret = query_unescape(&credentials[colon + 1..])?;
        Ok(Some((id, secret)))
    }
}

/// `r.Header.Get`: the first value, or an empty one.
pub fn header<'a>(headers: &'a HeaderMap, name: &HeaderName) -> &'a [u8] {
    headers.get(name).map_or(b"", |value| value.as_bytes())
}

fn has_form_body(method: &Method) -> bool {
    matches!(*method, Method::POST | Method::PUT | Method::PATCH)
}

/// The media type, in lower case, and its parameters.
fn content_type(headers: &HeaderMap) -> Result<(String, &[u8])> {
    match header(headers, &CONTENT_TYPE) {
        b"" => Ok(("application/octet-stream".to_string(), b"")),
        value => media_type::parse(value),
    }
}

/// Reads the body until it ends or has more than `limit` bytes.
async fn read_past(mut body: Body, limit: usize) -> Result<Bytes> {
    let mut out = Vec::new();
    while out.len() <= limit {
        let frame = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await;
        match frame {
            None => break,
            Some(Err(error)) => return Err(Error::from_display(error)),
            Some(Ok(frame)) => {
                if let Some(data) = frame.data_ref() {
                    out.extend_from_slice(data);
                }
            }
        }
    }
    Ok(out.into())
}
