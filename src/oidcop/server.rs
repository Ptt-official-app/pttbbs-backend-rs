use std::panic::resume_unwind;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use sha2::{Digest, Sha256};

use super::op::form::FormRequest;
use super::op::response::{Response, empty};
use super::op::{self, Config};
use super::{AUTH_CALLBACK_PATH, AUTH_CALLBACK_SECRET_PARAM, Storage};
use crate::configutil::Global;
use crate::gocompat::binding::query_unescape;
use crate::gocompat::error::Result;
use crate::gocompat::query::query_escape;
use crate::schema;
use crate::types::{
    OIDC_OP_IS_ALLOW_HTTP, OIDC_OP_ISSUER, OIDC_OP_KEY, OIDC_OP_KEY_ID, OIDC_OP_POST_LOGOUT_URL,
};

pub type Provider = op::Provider<Storage>;

pub static PROVIDER: Global<Option<Arc<Provider>>> = Global::new(|| None);

/// Creates the provider from the config and makes it the [`PROVIDER`].
pub fn new_provider() -> Result<Arc<Provider>> {
    let config = Config {
        issuer: OIDC_OP_ISSUER.get(),
        allow_insecure: OIDC_OP_IS_ALLOW_HTTP.get(),
        crypto_key: Sha256::digest(OIDC_OP_KEY.get()).into(),
        crypto_key_id: OIDC_OP_KEY_ID.get(),
        // will be used if the end_session endpoint is called without a post_logout_redirect_uri
        default_logout_redirect_uri: OIDC_OP_POST_LOGOUT_URL.get(),
    };
    let provider = Arc::new(Provider::new(config, Storage::new()?)?);
    PROVIDER.set(Some(provider.clone()));
    Ok(provider)
}

/// `AUTH_CALLBACK_URL`: where the login page sends the browser that logged in. It panics without
/// a [`PROVIDER`], as in Go.
pub fn auth_callback_url(oidc_id: &str, callback_secret: &str) -> String {
    let Some(provider) = PROVIDER.get() else {
        panic!("the OpenID provider is not initialized");
    };
    let callback_url = provider.auth_callback_url(oidc_id);
    let callback_secret = query_escape(callback_secret);
    format!("{callback_url}&{AUTH_CALLBACK_SECRET_PARAM}={callback_secret}")
}

/// The handler of the routes in `InitGinRouter`:
///
/// - GET `/.well-known/openid-configuration`
/// - GET and POST `/api/oidc/*path`
///
/// The provider adds CORS headers of its own. Those of the whole site apply to these routes too.
pub async fn handle(provider: Arc<Provider>, request: Request<Body>) -> Response {
    // A server drops the future of a handler when the client goes away, but the secret, the code
    // or the refresh token may be used up by then. A task of its own runs to its end.
    let served = tokio::spawn(async move {
        match require_auth_callback_secret(request).await {
            Ok(request) => provider.handle(request).await,
            Err(status) => empty(status),
        }
    });
    // Nothing aborts the task, so the error is a panic.
    served
        .await
        .unwrap_or_else(|error| resume_unwind(error.into_panic()))
}

/// Lets the auth callback through only with the
/// one-time secret that api.Login returned to the browser that logged in.
///
/// The OP callback only checks that the auth request is done, so anyone
/// who knows the auth request id could otherwise fetch the code.
async fn require_auth_callback_secret(
    request: Request<Body>,
) -> std::result::Result<Request<Body>, StatusCode> {
    // The secret is also asked for if the path is escaped in a way that the provider does not
    // accept. The path has no "+", so the escapes of a query are the same.
    let path = query_unescape(request.uri().path().as_bytes());
    if path.as_deref() != Ok(AUTH_CALLBACK_PATH) {
        return Ok(request);
    }

    // The provider reads id from the form (POST body before query),
    // so read it the same way; otherwise a body id could bypass the check.
    let request = FormRequest::read(request).await;
    let form = request.parse();
    if form.error.is_some() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let auth_req_id = form.get("id");
    let callback_secret = form.get(AUTH_CALLBACK_SECRET_PARAM);

    match schema::consume_auth_request_callback_secret(auth_req_id, callback_secret).await {
        Ok(true) => Ok(request.into_request()),
        Ok(false) => Err(StatusCode::FORBIDDEN),
        Err(e) => {
            tracing::error!(
                "oidcop.requireAuthCallbackSecret: unable to ConsumeAuthRequestCallbackSecret: authReqID: {auth_req_id} e: {e}"
            );
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}
