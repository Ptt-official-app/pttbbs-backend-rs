//! The requests of `schema` as the provider sees them.

use super::op::storage::{AuthRequest, RefreshTokenRequest, TokenRequest};
use crate::gocompat::{Slice, Time};
use crate::oidc::oidc::{CodeChallenge, ResponseMode, ResponseType};
use crate::schema::{OIDCAuthRequest, OIDCRefreshTokenRequest};

/// The client, the time of the login and how the user logged in.
///
/// The time is the stored one. It is not looked up in the login of the auth request.
pub fn get_info_from_request(
    request: &TokenRequest<'_, OIDCAuthRequest, OIDCRefreshTokenRequest>,
) -> (String, Time, Slice<String>) {
    match request {
        // Code Flow (with scope offline_access)
        TokenRequest::Auth(request) => (
            request.client_id.clone(),
            request.auth_time,
            request.get_amr().clone(),
        ),
        TokenRequest::Refresh(request) => (
            request.0.application_id.clone(),
            request.0.auth_time,
            request.0.amr.clone(),
        ),
        TokenRequest::Jwt(_) => Default::default(),
    }
}

impl AuthRequest for OIDCAuthRequest {
    fn id(&self) -> &str {
        self.get_id()
    }

    fn acr(&self) -> &str {
        self.get_acr()
    }

    fn amr(&self) -> &Slice<String> {
        self.get_amr()
    }

    fn audience(&self) -> &Slice<String> {
        self.get_audience()
    }

    fn client_id(&self) -> &str {
        self.get_client_id()
    }

    fn code_challenge(&self) -> Option<&CodeChallenge> {
        self.get_code_challenge()
    }

    fn nonce(&self) -> &str {
        self.get_nonce()
    }

    fn redirect_uri(&self) -> &str {
        self.get_redirect_uri()
    }

    fn response_type(&self) -> &ResponseType {
        self.get_response_type()
    }

    fn response_mode(&self) -> &ResponseMode {
        self.get_response_mode()
    }

    fn scopes(&self) -> &Slice<String> {
        self.get_scopes()
    }

    fn state(&self) -> &str {
        self.get_state()
    }

    async fn auth_time(&mut self) -> Time {
        self.get_auth_time().await
    }

    async fn subject(&mut self) -> String {
        self.get_subject().await.to_string()
    }

    async fn done(&mut self) -> bool {
        OIDCAuthRequest::done(self).await
    }
}

impl RefreshTokenRequest for OIDCRefreshTokenRequest {
    fn amr(&self) -> &Slice<String> {
        self.get_amr()
    }

    fn audience(&self) -> &Slice<String> {
        self.get_audience()
    }

    fn auth_time(&self) -> Time {
        self.get_auth_time()
    }

    fn client_id(&self) -> &str {
        self.get_client_id()
    }

    fn scopes(&self) -> &Slice<String> {
        self.get_scopes()
    }

    fn subject(&self) -> &str {
        self.get_subject()
    }

    fn set_current_scopes(&mut self, scopes: Slice<String>) {
        OIDCRefreshTokenRequest::set_current_scopes(self, scopes);
    }
}
