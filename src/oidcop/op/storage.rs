use std::fmt;
use std::future::Future;

use crate::gocompat::time::{Duration, Time};
use crate::gocompat::{self, Slice};
use crate::oidc::oidc::userinfo::UserInfo;
use crate::oidc::oidc::{self, CodeChallenge, GrantType, ResponseMode, ResponseType};
use crate::oidc::op::{AccessTokenType, ApplicationType};

/// `op.Client`. The provider relies on what is the same for every client of the backend:
/// `AuthMethod` is none, `DevMode` is off, `ClockSkew` is zero, every scope is allowed and none
/// is restricted.
pub trait Client: Send + Sync {
    fn id(&self) -> &str;
    fn application_type(&self) -> ApplicationType;
    fn access_token_type(&self) -> AccessTokenType;
    fn redirect_uris(&self) -> &[String];
    fn post_logout_redirect_uris(&self) -> &[String];
    fn response_types(&self) -> &[ResponseType];
    fn grant_types(&self) -> &[GrantType];
    fn login_url(&self, auth_request_id: &str) -> String;
    fn id_token_lifetime(&self) -> Duration;
}

/// `op.AuthRequest`. The login is stored apart from the request, so the methods that depend on it
/// may have to load it.
pub trait AuthRequest: Send + Sync {
    fn id(&self) -> &str;
    fn acr(&self) -> &str;
    fn amr(&self) -> &Slice<String>;
    fn audience(&self) -> &Slice<String>;
    fn client_id(&self) -> &str;
    fn code_challenge(&self) -> Option<&CodeChallenge>;
    fn nonce(&self) -> &str;
    fn redirect_uri(&self) -> &str;
    fn response_type(&self) -> &ResponseType;
    fn response_mode(&self) -> &ResponseMode;
    fn scopes(&self) -> &Slice<String>;
    fn state(&self) -> &str;
    fn auth_time(&mut self) -> impl Future<Output = Time> + Send;
    fn subject(&mut self) -> impl Future<Output = String> + Send;
    fn done(&mut self) -> impl Future<Output = bool> + Send;
}

/// `op.RefreshTokenRequest`.
pub trait RefreshTokenRequest: Send + Sync {
    fn amr(&self) -> &Slice<String>;
    fn audience(&self) -> &Slice<String>;
    fn auth_time(&self) -> Time;
    fn client_id(&self) -> &str;
    fn scopes(&self) -> &Slice<String>;
    fn subject(&self) -> &str;
    fn set_current_scopes(&mut self, scopes: Slice<String>);
}

/// `oidc.JWTTokenRequest`, as far as the client credentials grant fills it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JwtTokenRequest {
    pub subject: String,
    pub audience: Slice<String>,
    pub scopes: Slice<String>,
}

/// `op.TokenRequest`. Go finds out by a type switch which one it is.
pub enum TokenRequest<'a, A, R> {
    Auth(&'a mut A),
    Refresh(&'a mut R),
    Jwt(&'a JwtTokenRequest),
}

impl<A: AuthRequest, R: RefreshTokenRequest> TokenRequest<'_, A, R> {
    pub async fn subject(&mut self) -> String {
        match self {
            TokenRequest::Auth(request) => request.subject().await,
            TokenRequest::Refresh(request) => request.subject().to_string(),
            TokenRequest::Jwt(request) => request.subject.clone(),
        }
    }

    pub fn audience(&self) -> &Slice<String> {
        match self {
            TokenRequest::Auth(request) => request.audience(),
            TokenRequest::Refresh(request) => request.audience(),
            TokenRequest::Jwt(request) => &request.audience,
        }
    }

    pub fn scopes(&self) -> &Slice<String> {
        match self {
            TokenRequest::Auth(request) => request.scopes(),
            TokenRequest::Refresh(request) => request.scopes(),
            TokenRequest::Jwt(request) => &request.scopes,
        }
    }
}

/// The only key of the backend, which signs with EdDSA.
#[derive(Clone)]
pub struct SigningKey {
    pub id: String,
    pub key: ed25519_dalek::SigningKey,
}

/// The parts of a `jose.JSONWebKey` that the backend stores for a client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonWebKey {
    pub key_id: String,
    pub key: Vec<u8>,
}

/// An error that the provider reports to the client. One that is not an [`oidc::Error`] becomes a
/// `server_error` with its text as the description, unless the provider expects it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    Oidc(oidc::Error),
    /// `op.ErrInvalidRefreshToken`: the token given to `get_refresh_token_info` is none.
    InvalidRefreshToken,
    Other(gocompat::Error),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StorageError::Oidc(error) => error.fmt(f),
            StorageError::InvalidRefreshToken => f.write_str("invalid_refresh_token"),
            StorageError::Other(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<oidc::Error> for StorageError {
    fn from(error: oidc::Error) -> Self {
        StorageError::Oidc(error)
    }
}

impl From<gocompat::Error> for StorageError {
    fn from(error: gocompat::Error) -> Self {
        StorageError::Other(error)
    }
}

pub type Result<T> = std::result::Result<T, StorageError>;

/// The request that a [`Storage`] creates tokens for.
pub type StorageTokenRequest<'a, S> =
    TokenRequest<'a, <S as Storage>::AuthRequest, <S as Storage>::RefreshTokenRequest>;

/// `op.Storage` and `op.ClientCredentialsStorage`, without the methods that the provider never
/// calls or whose results it never uses in the configuration of the backend:
/// `GetPrivateClaimsFromScopes`, `SetUserinfoFromScopes`, `SetIntrospectionFromToken`,
/// `ValidateJWTProfileScopes` and `Health`.
pub trait Storage: Sized + Send + Sync + 'static {
    type Client: Client;
    type AuthRequest: AuthRequest;
    type RefreshTokenRequest: RefreshTokenRequest;

    /// `SigningKey`, `SignatureAlgorithms` and `KeySet`.
    fn signing_key(&self) -> &SigningKey;

    /// The user ID is that of an `id_token_hint`. It is always empty, since the provider accepts
    /// no hint.
    fn create_auth_request(
        &self,
        request: &oidc::AuthRequest,
        user_id: &str,
    ) -> impl Future<Output = Result<Self::AuthRequest>> + Send;

    fn auth_request_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Self::AuthRequest>> + Send;

    fn auth_request_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Self::AuthRequest>> + Send;

    fn save_auth_code(&self, id: &str, code: &str) -> impl Future<Output = Result<()>> + Send;

    fn delete_auth_request(&self, id: &str) -> impl Future<Output = Result<()>> + Send;

    /// Returns the ID of the token and when it expires.
    fn create_access_token(
        &self,
        request: StorageTokenRequest<'_, Self>,
    ) -> impl Future<Output = Result<(String, Time)>> + Send;

    /// Returns the ID of the access token, the refresh token and when the access token expires.
    fn create_access_and_refresh_tokens(
        &self,
        request: StorageTokenRequest<'_, Self>,
        current_refresh_token: &str,
    ) -> impl Future<Output = Result<(String, String, Time)>> + Send;

    fn token_request_by_refresh_token(
        &self,
        refresh_token: &str,
    ) -> impl Future<Output = Result<Self::RefreshTokenRequest>> + Send;

    fn terminate_session(
        &self,
        user_id: &str,
        client_id: &str,
    ) -> impl Future<Output = Result<()>> + Send;

    fn revoke_token(
        &self,
        token_or_token_id: &str,
        user_id: &str,
        client_id: &str,
    ) -> impl Future<Output = std::result::Result<(), oidc::Error>> + Send;

    /// Returns the ID of the user and that of the token.
    fn get_refresh_token_info(
        &self,
        client_id: &str,
        token: &str,
    ) -> impl Future<Output = Result<(String, String)>> + Send;

    fn get_client_by_client_id(
        &self,
        client_id: &str,
    ) -> impl Future<Output = Result<Self::Client>> + Send;

    fn authorize_client_id_secret(
        &self,
        client_id: &str,
        client_secret: &str,
    ) -> impl Future<Output = Result<()>> + Send;

    fn client_credentials(
        &self,
        client_id: &str,
        client_secret: &str,
    ) -> impl Future<Output = Result<Self::Client>> + Send;

    fn client_credentials_token_request(
        &self,
        client_id: &str,
        scopes: Slice<String>,
    ) -> impl Future<Output = Result<JwtTokenRequest>> + Send;

    fn set_userinfo_from_token(
        &self,
        userinfo: &mut UserInfo,
        token_id: &str,
        subject: &str,
        origin: &str,
    ) -> impl Future<Output = Result<()>> + Send;

    fn get_key_by_id_and_client_id(
        &self,
        key_id: &str,
        client_id: &str,
    ) -> impl Future<Output = Result<JsonWebKey>> + Send;
}
