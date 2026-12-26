use axum::body::Body;
use axum::http::StatusCode;
use axum::http::header::{CONTENT_TYPE, HeaderValue};
use axum::response::Response;

use super::{ApiResult, Context, ERR_INVALID_REDIRECT, ErrResult, Failure, RedirectResult};
use crate::gocompat::error::Error;
use crate::gocompat::{GoValue, json};
use crate::oidcop::op::response::redirect_with_status;
use crate::pttbbs::bbs::UUserID;

const JSON: HeaderValue = HeaderValue::from_static("application/json; charset=utf-8");
const TEXT: HeaderValue = HeaderValue::from_static("text/plain; charset=utf-8");

/// `processResult`.
pub fn process_result<R: GoValue>(
    c: &Context,
    result: ApiResult<R>,
    user_id: &UUserID,
) -> Response {
    let failure = match result {
        Ok(result) => return json(c, 200, Some(&result)),
        Err(failure) => failure,
    };
    match failure.status_code {
        // In Go, only the status code tells whether a handler has failed.
        200 => json(c, 200, None),
        303 => {
            let result = ErrResult {
                msg: ERR_INVALID_REDIRECT.to_string(),
                token_user: user_id.clone(),
            };
            json(c, 500, Some(&result))
        }
        _ => process_failure(c, &failure, user_id),
    }
}

/// `processRedirectResult`.
pub fn process_redirect_result(c: &Context, result: RedirectResult, user_id: &UUserID) -> Response {
    match result {
        Ok(redirect) => see_other(c, &redirect.path),
        // Go returns the status code with an empty path here.
        Err(failure) if failure.status_code == 303 => see_other(c, ""),
        Err(failure) => process_failure(c, &failure, user_id),
    }
}

pub(super) fn process_failure(c: &Context, failure: &Failure, user_id: &UUserID) -> Response {
    let result = ErrResult {
        msg: err_msg(c, failure.status_code, failure.error.as_ref()),
        token_user: user_id.clone(),
    };
    json(c, failure.status_code, Some(&result))
}

/// The error message, or the text of the status code if there is no error or the status is 5xx.
///
/// 5xx errors come from mongo, redis, go-pttbbs and the file system and may contain internal
/// hosts, urls and file paths, so they are only logged.
fn err_msg(c: &Context, status_code: isize, error: Option<&Error>) -> String {
    let Some(error) = error else {
        return status_text(status_code).to_string();
    };
    if status_code >= 500 {
        let (method, path) = (c.method(), c.path());
        tracing::error!("errMsg: {method} {path}: status: {status_code} e: {error}");
        return status_text(status_code).to_string();
    }
    error.to_string()
}

/// `processStringResult`.
pub fn process_string_result(
    c: &Context,
    content: Vec<u8>,
    content_type: Option<&str>,
) -> Response {
    let content_type = content_type.and_then(|value| HeaderValue::from_str(value).ok());
    respond(c, 200, content_type.unwrap_or(TEXT), content)
}

pub(super) fn see_other(c: &Context, path: &str) -> Response {
    let mut response = redirect_with_status(c.parts(), StatusCode::SEE_OTHER, path);
    c.write_headers(&mut response);
    response
}

/// `c.JSON`. `None` is Go's nil.
fn json(c: &Context, status_code: isize, value: Option<&dyn GoValue>) -> Response {
    let body = match value.map_or_else(|| Ok(b"null".to_vec()), json::to_vec) {
        Ok(body) => body,
        Err(e) => {
            // The status is written before gin encodes the value.
            tracing::error!("unable to encode the response: {e}");
            Vec::new()
        }
    };
    respond(c, status_code, JSON, body)
}

fn respond(
    c: &Context,
    status_code: isize,
    content_type: HeaderValue,
    body: impl Into<Body>,
) -> Response {
    let status = to_status(status_code);
    let is_body_allowed = !matches!(status, StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED)
        && !status.is_informational();
    let body = if is_body_allowed {
        body.into()
    } else {
        Body::empty()
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(CONTENT_TYPE, content_type);
    c.write_headers(&mut response);
    response
}

/// gin ignores a status code that is not positive, and `net/http` panics when it writes one that
/// does not have three digits.
fn to_status(status_code: isize) -> StatusCode {
    if status_code <= 0 {
        return StatusCode::OK;
    }
    let status = u16::try_from(status_code).ok();
    let status = status.and_then(|code| StatusCode::from_u16(code).ok());
    status.unwrap_or_else(|| panic!("invalid WriteHeader code {status_code}"))
}

/// `http.StatusText`.
pub fn status_text(status_code: isize) -> &'static str {
    match status_code {
        203 => "Non-Authoritative Information",
        413 => "Request Entity Too Large",
        414 => "Request URI Too Long",
        416 => "Requested Range Not Satisfiable",
        _ => u16::try_from(status_code)
            .ok()
            .and_then(|code| StatusCode::from_u16(code).ok()?.canonical_reason())
            .unwrap_or_default(),
    }
}
