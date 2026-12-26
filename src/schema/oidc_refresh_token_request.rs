use super::OIDCRefreshToken;
use crate::gocompat::{Slice, Time};

/// `op.RefreshTokenRequest`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OIDCRefreshTokenRequest(pub OIDCRefreshToken);

impl OIDCRefreshTokenRequest {
    pub fn new(token: OIDCRefreshToken) -> Self {
        OIDCRefreshTokenRequest(token)
    }

    pub fn get_amr(&self) -> &Slice<String> {
        &self.0.amr
    }

    pub fn get_audience(&self) -> &Slice<String> {
        &self.0.audience
    }

    pub fn get_auth_time(&self) -> Time {
        self.0.auth_time
    }

    pub fn get_client_id(&self) -> &str {
        &self.0.application_id
    }

    pub fn get_scopes(&self) -> &Slice<String> {
        &self.0.scopes
    }

    pub fn get_subject(&self) -> &str {
        &self.0.subject
    }

    pub fn set_current_scopes(&mut self, scopes: Slice<String>) {
        self.0.scopes = scopes;
    }
}
