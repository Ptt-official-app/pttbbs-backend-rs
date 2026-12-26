use axum::http::StatusCode;

use super::assertion::JWT_ASSERTION;
use super::environment::Environment;
use super::error::{client_auth_error, request_error};
use super::form::FormRequest;
use super::provider::Provider;
use super::response::{self, Response};
use super::schema::Fields;
use super::storage::{Storage, StorageError};
use super::token_request::invalid_basic_auth;
use crate::oidc::oidc::{Error, ErrorType, new_error};

const ACCESS_TOKEN_HINT: &str = "access_token";

struct Revocation {
    token: String,
    token_type_hint: String,
    client_id: String,
}

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.Revoke`.
    pub(super) async fn revoke(&self, request: &FormRequest) -> Response {
        match self.try_revoke(request).await {
            Ok(()) => response::json(StatusCode::OK, None),
            Err(error) => request_error(error),
        }
    }

    async fn try_revoke(&self, request: &FormRequest) -> Result<(), Error> {
        let mut revocation = self.parse_revocation(request).await?;
        let client_id = &revocation.client_id;
        let mut refresh_token = None;
        if revocation.token_type_hint != ACCESS_TOKEN_HINT {
            let result = self
                .storage
                .get_refresh_token_info(client_id, &revocation.token)
                .await;
            refresh_token = match result {
                Ok(info) => Some(info),
                Err(StorageError::InvalidRefreshToken) => None,
                Err(error) => {
                    return Err(new_error(ErrorType::ServerError).with_parent(error));
                }
            };
        }
        let mut subject = String::new();
        if let Some((user_id, token_id)) = refresh_token {
            (subject, revocation.token) = (user_id, token_id);
        } else if let Some(owner) = self.token_owner(&revocation.token) {
            (subject, revocation.token) = (owner.subject, owner.token_id);
        }
        self.storage
            .revoke_token(&revocation.token, &subject, client_id)
            .await
    }

    /// `op.ParseTokenRevocationRequest`.
    async fn parse_revocation(&self, request: &FormRequest) -> Result<Revocation, Error> {
        let form = request.parse();
        if let Some(error) = form.error {
            return Err(new_error(ErrorType::InvalidRequest)
                .with_description("unable to parse request")
                .with_parent(error));
        }
        let fields = Fields::new(&form);
        for embedded in ["revocationrequest", "clientassertionparams"] {
            fields.reject_struct(embedded).map_err(|error| {
                new_error(ErrorType::InvalidRequest)
                    .with_description("error decoding form")
                    .with_parent(error)
            })?;
        }
        // The Go structs of these fields are embedded, which also makes the longer names work.
        let embedded = |outer: &str, name: &str| match fields.text(name) {
            value if value.is_empty() => fields.text(&format!("{outer}.{name}")),
            value => value,
        };
        let assertion_type = embedded("clientassertionparams", "client_assertion_type");
        if assertion_type == JWT_ASSERTION {
            let assertion = embedded("clientassertionparams", "client_assertion");
            return Err(self.verify_assertion(&assertion).await);
        }
        let mut revocation = Revocation {
            token: embedded("revocationrequest", "token"),
            token_type_hint: embedded("revocationrequest", "token_type_hint"),
            client_id: fields.text("client_id"),
        };
        if let Some((client_id, secret)) = request.basic_auth().map_err(invalid_basic_auth)? {
            self.authorize_client(&client_id, &secret).await?;
            revocation.client_id = client_id;
            return Ok(revocation);
        }
        if revocation.client_id.is_empty() {
            return Err(
                new_error(ErrorType::InvalidClient).with_description("invalid authorization")
            );
        }
        self.client(&revocation.client_id).await?;
        let secret = fields.text("client_secret");
        if !secret.is_empty() {
            self.authorize_client(&revocation.client_id, &secret)
                .await?;
        }
        Ok(revocation)
    }

    /// `op.AuthorizeClientIDSecret`.
    async fn authorize_client(&self, client_id: &str, client_secret: &str) -> Result<(), Error> {
        let result = self
            .storage
            .authorize_client_id_secret(client_id, client_secret)
            .await;
        result.map_err(|error| {
            let expected = new_error(ErrorType::InvalidClient)
                .with_description("invalid client_id / client_secret");
            client_auth_error(expected, error)
        })
    }
}
