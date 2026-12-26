use super::op::storage;
use crate::gocompat::Duration;
use crate::oidc::oidc::{GrantType, ResponseType};
use crate::oidc::op::{AccessTokenType, ApplicationType};
use crate::schema;

impl storage::Client for schema::Client {
    fn id(&self) -> &str {
        self.get_id()
    }

    fn application_type(&self) -> ApplicationType {
        self.application_type()
    }

    fn access_token_type(&self) -> AccessTokenType {
        self.access_token_type()
    }

    fn redirect_uris(&self) -> &[String] {
        self.redirect_uris()
    }

    fn post_logout_redirect_uris(&self) -> &[String] {
        self.post_logout_redirect_uris()
    }

    fn response_types(&self) -> &[ResponseType] {
        self.response_types()
    }

    fn grant_types(&self) -> &[GrantType] {
        self.grant_types()
    }

    fn login_url(&self, auth_request_id: &str) -> String {
        self.login_url(auth_request_id)
    }

    fn id_token_lifetime(&self) -> Duration {
        self.id_token_lifetime()
    }
}
