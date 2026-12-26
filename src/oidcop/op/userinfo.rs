use axum::http::StatusCode;
use axum::http::header::{AUTHORIZATION, ORIGIN};
use tracing::warn;

use super::environment::Environment;
use super::form::FormRequest;
use super::provider::Provider;
use super::response::{self, Response};
use super::schema::Fields;
use super::storage::{Storage, StorageError};
use crate::gocompat::gostring::decode_utf8;
use crate::oidc::oidc::error::ErrorResponse;
use crate::oidc::oidc::userinfo::UserInfo;

const PREFIX_BEARER: &[u8] = b"Bearer ";

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.Userinfo`.
    pub(super) async fn userinfo(&self, request: &FormRequest) -> Response {
        let unauthorized = |text| response::text_error(StatusCode::UNAUTHORIZED, text);
        let Some(access_token) = access_token(request) else {
            return unauthorized("access token missing");
        };
        let Some(owner) = self.token_owner(&access_token) else {
            return unauthorized("access token invalid");
        };
        let mut userinfo = UserInfo::default();
        let origin = decode_utf8(request.header(&ORIGIN));
        let result = self
            .storage
            .set_userinfo_from_token(&mut userinfo, &owner.token_id, &owner.subject, &origin)
            .await;
        let Err(error) = result else {
            return response::json(StatusCode::OK, Some(&userinfo));
        };
        warn!(error = ?error.to_string(), "oidcop: userinfo");
        let error = match &error {
            StorageError::Oidc(error) => ErrorResponse::from(error),
            // Go writes the exported fields of the error, of which there are none.
            _ => return response::json(StatusCode::FORBIDDEN, Some(&serde_json::json!({}))),
        };
        response::json(StatusCode::FORBIDDEN, Some(&error))
    }
}

/// `None` if the form cannot be parsed.
fn access_token(request: &FormRequest) -> Option<String> {
    let header = request.header(&AUTHORIZATION);
    if let Some((scheme, token)) = header.split_at_checked(PREFIX_BEARER.len())
        && scheme.eq_ignore_ascii_case(PREFIX_BEARER)
    {
        return Some(decode_utf8(token));
    }
    let form = request.parse();
    if form.error.is_some() {
        return None;
    }
    Some(Fields::new(&form).text("access_token"))
}
