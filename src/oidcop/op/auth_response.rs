//! The end of a login: the login page sends the user to `/auth/callback`, which hands a code or
//! tokens to the client.

use axum::http::StatusCode;

use super::environment::Environment;
use super::error::{auth_request_error, default_to_server_error, log};
use super::form::FormRequest;
use super::form_post;
use super::provider::Provider;
use super::response::{self, Response};
use super::storage::{AuthRequest, Result, Storage, StorageError};
use super::url::Url;
use crate::gocompat;
use crate::gocompat::binding::Values;
use crate::oidc::oidc::claims::AccessTokenResponse;
use crate::oidc::oidc::{self, Error, ErrorType, ResponseMode, ResponseType, new_error};

const ERR_MISSING_ID: gocompat::Error = gocompat::Error::new("auth request callback is missing id");

/// Where and how the client gets the response.
pub struct Target<'a> {
    pub redirect_uri: &'a str,
    pub response_type: &'a ResponseType,
    pub response_mode: &'a ResponseMode,
    pub state: &'a str,
}

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.AuthorizeCallback`.
    pub(super) async fn authorize_callback(&self, request: &FormRequest) -> Response {
        let form = request.parse();
        if let Some(error) = &form.error {
            let error = format!("cannot parse form: {error}");
            return auth_request_error(gocompat::Error::from_display(error));
        }
        let id = form.get("id");
        if id.is_empty() {
            return auth_request_error(ERR_MISSING_ID);
        }
        let mut auth_request = match self.storage.auth_request_by_id(id).await {
            Ok(auth_request) => auth_request,
            Err(error) => return auth_request_error(error),
        };
        let result = self.login_response(&mut auth_request).await;
        let target = Target {
            redirect_uri: auth_request.redirect_uri(),
            response_type: auth_request.response_type(),
            response_mode: auth_request.response_mode(),
            state: auth_request.state(),
        };
        match result {
            Ok(params) => target.response(request, params),
            Err(error) => target.error(request, error),
        }
    }

    /// `op.AuthResponse`, up to the parameters for the client.
    async fn login_response(&self, request: &mut S::AuthRequest) -> Result<Values> {
        if !request.done().await {
            return Err(new_error(ErrorType::InteractionRequired)
                .with_description(
                    "Unfortunately, the user may be not logged in and/or additional interaction \
                     is required.",
                )
                .into());
        }
        let client = self
            .storage
            .get_client_by_client_id(request.client_id())
            .await?;
        if request.response_type().0 != oidc::RESPONSE_TYPE_CODE {
            let with_access_token = request.response_type().0 != oidc::RESPONSE_TYPE_ID_TOKEN_ONLY;
            let response = self
                .create_login_response(request, &client, with_access_token, "")
                .await?;
            return Ok(token_params(response));
        }
        let code = self.crypto.encrypt(&self.environment, request.id());
        self.storage.save_auth_code(request.id(), &code).await?;
        Ok(params([
            ("code", code),
            ("state", request.state().to_string()),
        ]))
    }
}

impl Target<'_> {
    fn response(&self, request: &FormRequest, params: Values) -> Response {
        if self.response_mode.0 == oidc::RESPONSE_MODE_FORM_POST {
            return form_post::response(self.redirect_uri, &params);
        }
        match self.url(params) {
            Ok(url) => response::redirect(&request.parts, &url),
            Err(error) => self.error(request, error),
        }
    }

    /// `op.AuthRequestError`.
    pub fn error(&self, request: &FormRequest, error: impl Into<StorageError>) -> Response {
        let bad_request = |text: &str| response::text_error(StatusCode::BAD_REQUEST, text);
        let error = error.into();
        let text = error.to_string();
        let error = default_to_server_error(error, &text);
        log("auth request", &error);
        if self.redirect_uri.is_empty() || error.is_redirect_disabled() {
            return bad_request(&error.description);
        }
        let params = params([
            ("error", error.error_type.as_str().to_string()),
            ("error_description", error.description),
            ("state", self.state.to_string()),
        ]);
        match self.url(params) {
            Ok(url) => response::redirect(&request.parts, &url),
            Err(error) => bad_request(&error.to_string()),
        }
    }

    /// `op.AuthResponseURL`.
    fn url(&self, params: Values) -> std::result::Result<String, Error> {
        let mut url = Url::parse(self.redirect_uri)
            .map_err(|error| new_error(ErrorType::ServerError).with_parent(error))?;
        if self.is_query() {
            url.add_query(params);
        } else {
            url.set_fragment(&params);
        }
        Ok(url.to_string())
    }

    fn is_query(&self) -> bool {
        match self.response_mode.0.as_str() {
            oidc::RESPONSE_MODE_QUERY => true,
            oidc::RESPONSE_MODE_FRAGMENT => false,
            _ => !matches!(
                self.response_type.0.as_str(),
                oidc::RESPONSE_TYPE_ID_TOKEN | oidc::RESPONSE_TYPE_ID_TOKEN_ONLY
            ),
        }
    }
}

/// Leaves out the empty ones.
fn params<const N: usize>(params: [(&str, String); N]) -> Values {
    params
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name.to_string(), vec![value]))
        .collect()
}

fn token_params(response: AccessTokenResponse) -> Values {
    let expires_in = match response.expires_in {
        0 => String::new(),
        expires_in => expires_in.to_string(),
    };
    let mut params = params([
        ("access_token", response.access_token),
        ("token_type", response.token_type),
        ("refresh_token", response.refresh_token),
        ("expires_in", expires_in),
        ("id_token", response.id_token),
        ("state", response.state),
    ]);
    let scopes = &response.scopes.0;
    if !scopes.is_empty() {
        params.insert("scope".to_string(), vec![scopes.join(" ")]);
    }
    params
}
