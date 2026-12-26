use axum::http::StatusCode;
use tracing::{error, warn};

use super::response::{self, Response};
use super::storage::StorageError;
use crate::oidc::oidc::error::ErrorResponse;
use crate::oidc::oidc::{Error, ErrorType, new_error};

/// `oidc.DefaultToServerError`.
pub fn default_to_server_error(error: StorageError, description: &str) -> Error {
    match error {
        StorageError::Oidc(error) => error,
        other => new_error(ErrorType::ServerError)
            .with_parent(other)
            .with_description(description),
    }
}

/// `RequestError`, which is also what the revocation endpoint sends.
pub fn request_error(error: impl Into<StorageError>) -> Response {
    let error = error.into();
    let text = error.to_string();
    let error = default_to_server_error(error, &text);
    log("request error", &error);
    let status = match error.error_type {
        ErrorType::InvalidClient => StatusCode::UNAUTHORIZED,
        ErrorType::ServerError => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::BAD_REQUEST,
    };
    response::json(status, Some(&ErrorResponse::from(&error)))
}

/// `AuthRequestError` before it is known where to redirect to.
pub fn auth_request_error(error: impl Into<StorageError>) -> Response {
    let error = error.into();
    let text = error.to_string();
    log("auth request", &default_to_server_error(error, &text));
    response::text_error(StatusCode::BAD_REQUEST, &text)
}

/// `clientAuthError`: a failure of the storage is not the client's fault.
pub fn client_auth_error(expected: Error, cause: StorageError) -> Error {
    match cause {
        StorageError::Oidc(error) if error.error_type == ErrorType::ServerError => error,
        cause => expected.with_parent(cause),
    }
}

/// The text of an error can come from the client, so its control characters are escaped.
pub fn log(what: &str, error: &Error) {
    let text = error.to_string();
    if error.error_type == ErrorType::ServerError {
        error!(error = ?text, "oidcop: {what}");
    } else {
        warn!(error = ?text, "oidcop: {what}");
    }
}
