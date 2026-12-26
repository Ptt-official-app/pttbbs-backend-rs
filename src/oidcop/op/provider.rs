use axum::body::Body;
use axum::http::{Request, StatusCode};

use super::cors;
use super::crypto::Crypto;
use super::environment::{Environment, SystemEnvironment};
use super::form::FormRequest;
use super::response::{self, Response};
use super::storage::Storage;
use super::url::Url;
use crate::gocompat::binding::parse_query;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::query::query_escape;

pub const DISCOVERY_PATH: &str = "/.well-known/openid-configuration";
pub const AUTH_PATH: &str = "/api/oidc/auth";
pub const AUTH_CALLBACK_PATH: &str = "/api/oidc/auth/callback";
pub const TOKEN_PATH: &str = "/api/oidc/token";
pub const USERINFO_PATH: &str = "/api/oidc/user";
pub const REVOCATION_PATH: &str = "/api/oidc/revoke";
pub const END_SESSION_PATH: &str = "/api/oidc/end_session";
pub const KEYS_PATH: &str = "/api/oidc/keys";

/// The methods that chi knows. It answers others with 405 whatever the path is.
const METHODS: [&str; 10] = [
    "GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "TRACE", "CONNECT", "QUERY",
];

/// What differs between installations. The rest of `op.Config` is that of `oidcop/server.go`.
pub struct Config {
    pub issuer: String,
    /// `op.WithAllowInsecure`: the issuer may be an `http` URL.
    pub allow_insecure: bool,
    pub crypto_key: [u8; 32],
    pub crypto_key_id: String,
    pub default_logout_redirect_uri: String,
}

/// `op.Provider`. Pass every request to [`Provider::handle`].
pub struct Provider<S, E = SystemEnvironment> {
    pub(super) storage: S,
    pub(super) environment: E,
    pub(super) issuer: String,
    pub(super) crypto: Crypto,
    pub(super) default_logout_redirect_uri: String,
}

impl<S: Storage> Provider<S> {
    /// Fails if the issuer is not acceptable.
    pub fn new(config: Config, storage: S) -> Result<Self> {
        Provider::with_environment(config, storage, SystemEnvironment)
    }
}

impl<S: Storage, E: Environment> Provider<S, E> {
    pub fn with_environment(config: Config, storage: S, environment: E) -> Result<Self> {
        check_issuer(&config.issuer, config.allow_insecure)?;
        Ok(Provider {
            storage,
            environment,
            issuer: config.issuer,
            crypto: Crypto::new(config.crypto_key, config.crypto_key_id),
            default_logout_redirect_uri: config.default_logout_redirect_uri,
        })
    }

    pub fn storage(&self) -> &S {
        &self.storage
    }

    /// `op.AuthCallbackURL`: where the login page sends the user back to.
    pub fn auth_callback_url(&self, auth_request_id: &str) -> String {
        let callback = self.endpoint(AUTH_CALLBACK_PATH);
        format!("{callback}?id={}", query_escape(auth_request_id))
    }

    /// `Endpoint.Absolute`.
    pub(super) fn endpoint(&self, path: &str) -> String {
        let issuer = self.issuer.strip_suffix('/').unwrap_or(&self.issuer);
        format!("{issuer}{path}")
    }

    /// `Provider.ServeHTTP`.
    ///
    /// Run this future to its end, also when the client goes away: do not drop it, but spawn it as
    /// a task of its own. One request makes several calls to the [`Storage`], for example to use
    /// up a code and then to store the tokens, and nothing undoes the first ones if the rest is
    /// never made.
    pub async fn handle(&self, request: Request<Body>) -> Response {
        let method = request.method();
        if let Some(response) = cors::preflight(method, request.headers()) {
            return response;
        }
        let cors_headers = cors::headers(method, request.headers());
        let mut response = self.route(request).await;
        response.headers_mut().extend(cors_headers);
        response
    }

    async fn route(&self, request: Request<Body>) -> Response {
        if !METHODS.contains(&request.method().as_str()) {
            return response::empty(StatusCode::METHOD_NOT_ALLOWED);
        }
        // chi compares the path as it was sent, so an escape that is not needed does not match.
        match request.uri().path() {
            DISCOVERY_PATH => self.discovery(),
            KEYS_PATH => self.keys(),
            AUTH_PATH => self.authorize(&FormRequest::read(request).await).await,
            AUTH_CALLBACK_PATH => {
                self.authorize_callback(&FormRequest::read(request).await)
                    .await
            }
            TOKEN_PATH => self.exchange(&FormRequest::read(request).await).await,
            USERINFO_PATH => self.userinfo(&FormRequest::read(request).await).await,
            REVOCATION_PATH => self.revoke(&FormRequest::read(request).await).await,
            END_SESSION_PATH => self.end_session(&FormRequest::read(request).await).await,
            _ => response::text_error(StatusCode::NOT_FOUND, "404 page not found"),
        }
    }
}

/// `ValidateIssuer`.
fn check_issuer(issuer: &str, allow_insecure: bool) -> Result<()> {
    if issuer.is_empty() {
        return Err(Error::new("missing issuer"));
    }
    let Ok(url) = Url::parse(issuer) else {
        return Err(Error::new("invalid url for issuer"));
    };
    if !url.has_host() {
        return Err(Error::new("host for issuer missing"));
    }
    if url.scheme != "https" && !(allow_insecure && url.scheme == "http") {
        return Err(Error::new("scheme for issuer must be `https`"));
    }
    // Go counts the parameters, so a query without any, such as `?&`, is accepted.
    let (params, _) = parse_query(url.raw_query.as_bytes());
    if url.has_fragment() || !params.is_empty() {
        return Err(Error::new("no fragments or query allowed for issuer"));
    }
    Ok(())
}
