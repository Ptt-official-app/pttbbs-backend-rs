//! The token endpoint: the grants and how clients authenticate.

use axum::http::StatusCode;

use super::access_token::has_grant_type;
use super::assertion::JWT_ASSERTION;
use super::environment::Environment;
use super::error::{client_auth_error, request_error};
use super::form::{Form, FormRequest};
use super::provider::Provider;
use super::response::{self, Response};
use super::schema::Fields;
use super::storage::{AuthRequest, Client, RefreshTokenRequest, Result, Storage, StorageError};
use crate::gocompat::Slice;
use crate::oidc::oidc::claims::AccessTokenResponse;
use crate::oidc::oidc::{self, CodeChallenge, Error, ErrorType, new_error, verify_code_challenge};

/// The fields that `AccessTokenRequest`, `RefreshTokenRequest` and `ClientCredentialsRequest`
/// share.
struct ClientFields {
    client_id: String,
    client_secret: String,
    client_assertion: String,
    client_assertion_type: String,
}

impl ClientFields {
    fn decode(fields: &Fields) -> Self {
        ClientFields {
            client_id: fields.text("client_id"),
            client_secret: fields.text("client_secret"),
            client_assertion: fields.text("client_assertion"),
            client_assertion_type: fields.text("client_assertion_type"),
        }
    }

    fn has_assertion(&self) -> bool {
        !self.client_assertion.is_empty() && !self.client_assertion_type.is_empty()
    }

    fn has_secret(&self) -> bool {
        !self.client_id.is_empty() && !self.client_secret.is_empty()
    }

    /// The part of `ParseAuthenticatedTokenRequest` after the form is decoded.
    fn authenticate(mut self, request: &FormRequest) -> std::result::Result<Self, Error> {
        let several_methods = || {
            new_error(ErrorType::InvalidRequest)
                .with_description("client authentication must not use more than one method")
        };
        if self.has_assertion() && self.has_secret() {
            return Err(several_methods());
        }
        let basic = request.basic_auth();
        if matches!(basic, Ok(None)) {
            return Ok(self);
        }
        if self.has_assertion() || self.has_secret() {
            return Err(several_methods());
        }
        if let Some(credentials) = basic.map_err(invalid_basic_auth)? {
            (self.client_id, self.client_secret) = credentials;
        }
        Ok(self)
    }
}

pub fn invalid_basic_auth(error: String) -> Error {
    new_error(ErrorType::InvalidClient)
        .with_description("invalid basic auth header")
        .with_parent(error)
}

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.Exchange`.
    pub(super) async fn exchange(&self, request: &FormRequest) -> Response {
        let form = request.parse_with_multipart();
        let result = match form.get("grant_type") {
            oidc::GRANT_TYPE_CODE => self.exchange_code(request, &form).await,
            oidc::GRANT_TYPE_REFRESH_TOKEN => self.exchange_refresh_token(request, &form).await,
            oidc::GRANT_TYPE_CLIENT_CREDENTIALS => {
                self.exchange_client_credentials(request, &form).await
            }
            oidc::GRANT_TYPE_BEARER => {
                let assertion = Fields::new(&form).text("assertion");
                Err(self.verify_assertion(&assertion).await.into())
            }
            "" => Err(new_error(ErrorType::InvalidRequest)
                .with_description("grant_type missing")
                .into()),
            other => Err(new_error(ErrorType::UnsupportedGrantType)
                .with_description(format!("{other} not supported"))
                .into()),
        };
        match result {
            Ok(tokens) => response::json(StatusCode::OK, Some(&tokens)),
            Err(error) => request_error(error),
        }
    }

    /// `op.CodeExchange`. The code is used up even if a later check fails.
    async fn exchange_code(
        &self,
        request: &FormRequest,
        form: &Form,
    ) -> Result<AccessTokenResponse> {
        let fields = Fields::new(form);
        let credentials = ClientFields::decode(&fields).authenticate(request)?;
        let code = fields.text("code");
        if code.is_empty() {
            return Err(new_error(ErrorType::InvalidRequest)
                .with_description("code missing")
                .into());
        }
        let mut auth_request = self
            .storage
            .auth_request_by_code(&code)
            .await
            .map_err(|error| {
                new_error(ErrorType::InvalidGrant)
                    .with_description("invalid code")
                    .with_parent(error)
            })?;
        let challenge = auth_request.code_challenge();
        authorize_code_challenge(&fields.text("code_verifier"), challenge)?;
        if credentials.client_assertion_type == JWT_ASSERTION {
            return Err(self
                .verify_assertion(&credentials.client_assertion)
                .await
                .into());
        }
        let has_challenge = challenge.is_some();
        let client = self.client(&credentials.client_id).await?;
        if !has_challenge {
            return Err(new_error(ErrorType::InvalidRequest)
                .with_description("PKCE required")
                .into());
        }
        if client.id() != auth_request.client_id() {
            return Err(new_error(ErrorType::InvalidGrant).into());
        }
        if !has_grant_type(&client, oidc::GRANT_TYPE_CODE) {
            return Err(new_error(ErrorType::UnauthorizedClient)
                .with_description("client missing grant type authorization_code")
                .into());
        }
        if fields.text("redirect_uri") != auth_request.redirect_uri() {
            return Err(new_error(ErrorType::InvalidGrant)
                .with_description("redirect_uri does not correspond")
                .into());
        }
        self.create_login_response(&mut auth_request, &client, true, &code)
            .await
    }

    /// `GetClientByClientID` where an unknown client is an authentication error.
    pub(super) async fn client(&self, client_id: &str) -> std::result::Result<S::Client, Error> {
        self.storage
            .get_client_by_client_id(client_id)
            .await
            .map_err(|error| client_auth_error(new_error(ErrorType::InvalidClient), error))
    }

    /// `op.RefreshTokenExchange`.
    async fn exchange_refresh_token(
        &self,
        request: &FormRequest,
        form: &Form,
    ) -> Result<AccessTokenResponse> {
        let fields = Fields::new(form);
        let credentials = ClientFields::decode(&fields).authenticate(request)?;
        let refresh_token = fields.text("refresh_token");
        if refresh_token.is_empty() {
            return Err(new_error(ErrorType::InvalidRequest)
                .with_description("refresh_token missing")
                .into());
        }
        if credentials.client_assertion_type == JWT_ASSERTION {
            return Err(self
                .verify_assertion(&credentials.client_assertion)
                .await
                .into());
        }
        let client = self
            .storage
            .get_client_by_client_id(&credentials.client_id)
            .await?;
        if !has_grant_type(&client, oidc::GRANT_TYPE_REFRESH_TOKEN) {
            return Err(new_error(ErrorType::UnauthorizedClient).into());
        }
        let mut token_request = self
            .storage
            .token_request_by_refresh_token(&refresh_token)
            .await
            .map_err(|error| new_error(ErrorType::InvalidGrant).with_parent(error))?;
        if client.id() != token_request.client_id() {
            return Err(new_error(ErrorType::InvalidGrant).into());
        }
        narrow_scopes(&mut token_request, fields.space_delimited("scope"))?;
        self.create_refresh_response(&mut token_request, &client, &refresh_token)
            .await
    }

    /// `op.ClientCredentialsExchange`.
    async fn exchange_client_credentials(
        &self,
        request: &FormRequest,
        form: &Form,
    ) -> Result<AccessTokenResponse> {
        let fields = Fields::new(form);
        let (client_id, client_secret) = match request.basic_auth().map_err(invalid_basic_auth)? {
            Some(credentials) => credentials,
            None => (fields.text("client_id"), fields.text("client_secret")),
        };
        let client = self
            .storage
            .client_credentials(&client_id, &client_secret)
            .await
            .map_err(|error| client_auth_error(new_error(ErrorType::InvalidClient), error))?;
        if !has_grant_type(&client, oidc::GRANT_TYPE_CLIENT_CREDENTIALS) {
            return Err(new_error(ErrorType::UnauthorizedClient).into());
        }
        let token_request = self
            .storage
            .client_credentials_token_request(&client_id, fields.space_delimited("scope"))
            .await?;
        self.create_client_credentials_response(&token_request, &client)
            .await
    }
}

/// `op.AuthorizeCodeChallenge`.
fn authorize_code_challenge(
    code_verifier: &str,
    challenge: Option<&CodeChallenge>,
) -> std::result::Result<(), Error> {
    let (error_type, description) = match (challenge, code_verifier) {
        (None, "") => return Ok(()),
        (None, _) => (
            ErrorType::InvalidRequest,
            "code_verifier unexpectedly provided",
        ),
        (Some(_), "") => (ErrorType::InvalidRequest, "code_verifier required"),
        _ if verify_code_challenge(challenge, code_verifier) => return Ok(()),
        _ => (ErrorType::InvalidGrant, "invalid code_verifier"),
    };
    Err(new_error(error_type).with_description(description))
}

/// `op.ValidateRefreshTokenScopes`.
fn narrow_scopes(
    request: &mut impl RefreshTokenRequest,
    requested: Slice<String>,
) -> std::result::Result<(), StorageError> {
    if requested.is_empty() {
        return Ok(());
    }
    if requested
        .iter()
        .any(|scope| !request.scopes().contains(scope))
    {
        return Err(new_error(ErrorType::InvalidScope).into());
    }
    request.set_current_scopes(requested);
    Ok(())
}
