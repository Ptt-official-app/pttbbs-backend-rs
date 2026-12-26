use super::access_token::CreatedTokens;
use super::environment::Environment;
use super::jws;
use super::provider::Provider;
use super::storage::{
    AuthRequest, Client, JwtTokenRequest, RefreshTokenRequest, Result, Storage, TokenRequest,
};
use crate::gocompat::Slice;
use crate::gocompat::time::{Duration, Time};
use crate::oidc::oidc::claims::{
    AccessTokenResponse, Audience, AuthenticationMethodsReferences, SpaceDelimitedArray,
    TokenClaims,
};

const BEARER_TOKEN: &str = "Bearer";

/// The claims of an ID token that depend on what the user or the client asked for.
struct Login {
    client_id: String,
    audience: Slice<String>,
    auth_time: Time,
    nonce: String,
    acr: String,
    amr: Slice<String>,
    subject: String,
    has_scopes: bool,
}

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.CreateTokenResponse` for a login. The code is empty in the implicit flow.
    pub(super) async fn create_login_response(
        &self,
        request: &mut S::AuthRequest,
        client: &S::Client,
        with_access_token: bool,
        code: &str,
    ) -> Result<AccessTokenResponse> {
        let tokens = if with_access_token {
            let request = TokenRequest::Auth(&mut *request);
            self.create_access_token(request, client.access_token_type(), client, "")
                .await?
        } else {
            CreatedTokens::default()
        };
        let login = Login {
            client_id: request.client_id().to_string(),
            audience: request.audience().clone(),
            auth_time: request.auth_time().await,
            nonce: request.nonce().to_string(),
            acr: request.acr().to_string(),
            amr: request.amr().clone(),
            subject: request.subject().await,
            has_scopes: !request.scopes().is_empty(),
        };
        let id_token = self.create_id_token(login, client, &tokens.access_token, code)?;
        self.storage.delete_auth_request(request.id()).await?;
        let mut response = token_response(tokens, request.scopes());
        response.id_token = id_token;
        // Only the implicit flow must return the state here.
        if code.is_empty() {
            response.state = request.state().to_string();
        }
        Ok(response)
    }

    /// `op.CreateTokenResponse` for a refresh token.
    pub(super) async fn create_refresh_response(
        &self,
        request: &mut S::RefreshTokenRequest,
        client: &S::Client,
        refresh_token: &str,
    ) -> Result<AccessTokenResponse> {
        let token_request = TokenRequest::Refresh(&mut *request);
        let tokens = self
            .create_access_token(
                token_request,
                client.access_token_type(),
                client,
                refresh_token,
            )
            .await?;
        let login = Login {
            client_id: request.client_id().to_string(),
            audience: request.audience().clone(),
            auth_time: request.auth_time(),
            nonce: String::new(),
            acr: String::new(),
            amr: request.amr().clone(),
            subject: request.subject().to_string(),
            has_scopes: !request.scopes().is_empty(),
        };
        let id_token = self.create_id_token(login, client, &tokens.access_token, "")?;
        let mut response = token_response(tokens, request.scopes());
        response.id_token = id_token;
        Ok(response)
    }

    /// `op.CreateClientCredentialsTokenResponse`.
    pub(super) async fn create_client_credentials_response(
        &self,
        request: &JwtTokenRequest,
        client: &S::Client,
    ) -> Result<AccessTokenResponse> {
        let token_request = TokenRequest::Jwt(request);
        let tokens = self
            .create_access_token(token_request, client.access_token_type(), client, "")
            .await?;
        Ok(token_response(tokens, &request.scopes))
    }

    /// `op.CreateIDToken`.
    fn create_id_token(
        &self,
        login: Login,
        client: &S::Client,
        access_token: &str,
        code: &str,
    ) -> Result<String> {
        let now = self.environment.now();
        let lifetime = client.id_token_lifetime();
        let expiration = Time::from_unix(0, now.unix_nano().saturating_add(lifetime.0));
        let mut audience = login.audience;
        if !audience.contains(&login.client_id) {
            audience.push(login.client_id.clone());
        }
        let hash = |claim: &str| match claim {
            "" => String::new(),
            claim => jws::claim_hash(claim),
        };
        let claims = TokenClaims {
            issuer: self.issuer.clone(),
            // With scopes, Go overwrites the subject with that of the user info, which the storage
            // of the backend leaves empty.
            subject: if login.has_scopes {
                String::new()
            } else {
                login.subject
            },
            audience: Audience(audience),
            expiration: expiration.into(),
            issued_at: now.into(),
            auth_time: login.auth_time.into(),
            nonce: login.nonce,
            acr: login.acr,
            amr: AuthenticationMethodsReferences(login.amr),
            authorized_party: login.client_id.clone(),
            client_id: login.client_id,
            access_token_hash: hash(access_token),
            code_hash: hash(code),
            ..Default::default()
        };
        Ok(jws::sign(self.storage.signing_key(), &claims)?)
    }
}

fn token_response(tokens: CreatedTokens, scopes: &Slice<String>) -> AccessTokenResponse {
    AccessTokenResponse {
        access_token: tokens.access_token,
        token_type: BEARER_TOKEN.to_string(),
        refresh_token: tokens.refresh_token,
        // A negative number of seconds wraps around, as in Go on amd64.
        expires_in: (tokens.validity.0 / Duration::SECOND.0) as u64,
        scopes: SpaceDelimitedArray(scopes.clone()),
        ..Default::default()
    }
}
