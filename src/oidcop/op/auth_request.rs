//! The start of a login: `/auth` checks the request, stores it and sends the user to the login
//! page.

use super::auth_response::Target;
use super::environment::Environment;
use super::error::{auth_request_error, default_to_server_error};
use super::form::{Form, FormRequest};
use super::provider::Provider;
use super::response::{self, Response};
use super::schema::Fields;
use super::storage::{AuthRequest as _, Client, Storage};
use super::url::{self, Url};
use crate::gocompat;
use crate::oidc::language::parse_locales;
use crate::oidc::oidc::{self, AuthRequest, Display, Error, ErrorType, new_error};
use crate::oidc::op::{APPLICATION_TYPE_NATIVE, APPLICATION_TYPE_WEB};

const ERR_MISSING_CLIENT_ID: gocompat::Error =
    gocompat::Error::new("auth request is missing client_id");
const ERR_MISSING_REDIRECT_URI: gocompat::Error =
    gocompat::Error::new("auth request is missing redirect_uri");

const DISPLAYS: [&str; 4] = [
    oidc::DISPLAY_PAGE,
    oidc::DISPLAY_POPUP,
    oidc::DISPLAY_TOUCH,
    oidc::DISPLAY_WAP,
];

const CONTACT: &str =
    "If you have any questions, you may contact the administrator of the application.";

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.Authorize`.
    pub(super) async fn authorize(&self, request: &FormRequest) -> Response {
        let mut auth_request = match parse(request.parse()) {
            Ok(auth_request) => auth_request,
            Err(error) => return auth_request_error(error),
        };
        if !auth_request.request_param.is_empty() {
            return auth_request_error(self.verify_request_object(&auth_request).await);
        }
        if auth_request.client_id.is_empty() {
            return auth_request_error(ERR_MISSING_CLIENT_ID);
        }
        if auth_request.redirect_uri.is_empty() {
            return auth_request_error(ERR_MISSING_REDIRECT_URI);
        }

        let result = self.start_login(&mut auth_request).await;
        match result {
            Ok(login_url) => response::redirect(&request.parts, &login_url),
            Err(error) => Target {
                redirect_uri: &auth_request.redirect_uri,
                response_type: &auth_request.response_type,
                response_mode: &auth_request.response_mode,
                state: &auth_request.state,
            }
            .error(request, error),
        }
    }

    async fn start_login(&self, request: &mut AuthRequest) -> Result<String, Error> {
        let client = self
            .storage
            .get_client_by_client_id(&request.client_id)
            .await
            .map_err(|error| {
                Error::redirect_uri()
                    .with_description("unable to retrieve client by id")
                    .with_parent(error)
            })?;
        validate(request, &client)?;
        let auth_request = self
            .storage
            .create_auth_request(request, "")
            .await
            .map_err(|error| default_to_server_error(error, "unable to save auth request"))?;
        Ok(client.login_url(auth_request.id()))
    }
}

/// `op.ParseAuthorizeRequest`.
fn parse(form: Form) -> Result<AuthRequest, Error> {
    if let Some(error) = form.error {
        return Err(new_error(ErrorType::InvalidRequest)
            .with_description("cannot parse form")
            .with_parent(error));
    }
    let fields = Fields::new(&form);
    let max_age = fields.uint("max_age").map_err(|error| {
        new_error(ErrorType::InvalidRequest)
            .with_description("cannot parse auth request")
            .with_parent(error)
    })?;
    let locales = fields.value("ui_locales");
    Ok(AuthRequest {
        scopes: fields.space_delimited("scope"),
        response_type: fields.text("response_type").into(),
        client_id: fields.text("client_id"),
        redirect_uri: fields.text("redirect_uri"),
        state: fields.text("state"),
        nonce: fields.text("nonce"),
        response_mode: fields.text("response_mode").into(),
        display: match fields.value("display") {
            Some(display) if DISPLAYS.contains(&display) => Display(display.to_string()),
            _ => Display::default(),
        },
        prompt: fields.space_delimited("prompt"),
        max_age,
        ui_locales: locales
            .map(|locales| parse_locales(locales.split(' ')))
            .unwrap_or_default(),
        id_token_hint: fields.text("id_token_hint"),
        login_hint: fields.text("login_hint"),
        acr_values: fields.space_delimited("acr_values"),
        code_challenge: fields.text("code_challenge"),
        code_challenge_method: fields.text("code_challenge_method").into(),
        request_param: fields.text("request"),
    })
}

/// `op.ValidateAuthRequestClient`.
fn validate(request: &mut AuthRequest, client: &impl Client) -> Result<(), Error> {
    validate_redirect_uri(request, client)?;
    validate_prompt(request)?;
    if request.scopes.is_empty() {
        return Err(invalid_request(
            "The scope of your request is missing. Please ensure some scopes are requested.",
        ));
    }
    validate_response_type(request, client)?;
    let method = request.code_challenge_method.0.as_str();
    let is_supported = matches!(
        method,
        "" | oidc::CODE_CHALLENGE_METHOD_PLAIN | oidc::CODE_CHALLENGE_METHOD_S256
    );
    if !request.code_challenge.is_empty() && !is_supported {
        return Err(invalid_request(
            "The code_challenge_method is not supported.",
        ));
    }
    // The verifier does not allow EdDSA, with which this provider signs, so no hint is valid.
    if !request.id_token_hint.is_empty() {
        return Err(new_error(ErrorType::LoginRequired)
            .with_description(format!("The id_token_hint is invalid. {CONTACT}")));
    }
    Ok(())
}

fn invalid_request(problem: &str) -> Error {
    new_error(ErrorType::InvalidRequest).with_description(format!("{problem} {CONTACT}"))
}

/// `op.ValidateAuthReqRedirectURI`.
fn validate_redirect_uri(request: &AuthRequest, client: &impl Client) -> Result<(), Error> {
    let uri = &request.redirect_uri;
    let registered = client.redirect_uris();
    if !is_registered(client, registered, uri) {
        return Err(redirect_uri_error(
            "The requested redirect_uri is missing in the client configuration.",
        ));
    }
    if uri.starts_with("https://") {
        return Ok(());
    }
    let is_http = uri.starts_with("http://");
    let is_allowed = if client.application_type() == APPLICATION_TYPE_NATIVE {
        !is_http || url::parse_loopback(uri).is_some()
    } else {
        is_http
            && client.application_type() == APPLICATION_TYPE_WEB
            && request.response_type.0 == oidc::RESPONSE_TYPE_CODE
    };
    match (is_allowed, is_http) {
        (true, _) => Ok(()),
        (false, true) => Err(redirect_uri_error(
            "This client's redirect_uri is http and is not allowed.",
        )),
        (false, false) => Err(redirect_uri_error(
            "This client's redirect_uri is using a custom schema and is not allowed.",
        )),
    }
}

fn redirect_uri_error(problem: &str) -> Error {
    Error::redirect_uri().with_description(format!("{problem} {CONTACT}"))
}

/// Native apps listen on a port that they only know at run time (RFC 8252 section 7.3).
pub fn is_registered(client: &impl Client, registered: &[String], uri: &str) -> bool {
    if registered.iter().any(|registered| registered == uri) {
        return true;
    }
    if client.application_type() != APPLICATION_TYPE_NATIVE {
        return false;
    }
    let is_same_target = |uri: &Url, registered: &String| {
        url::parse_loopback(registered).is_some_and(|other| url::is_same_target(uri, &other))
    };
    url::parse_loopback(uri)
        .is_some_and(|uri| registered.iter().any(|other| is_same_target(&uri, other)))
}

/// `op.ValidateAuthReqPrompt`.
fn validate_prompt(request: &mut AuthRequest) -> Result<(), Error> {
    for prompt in &request.prompt {
        if prompt == oidc::PROMPT_NONE && request.prompt.len() > 1 {
            return Err(new_error(ErrorType::InvalidRequest).with_description(
                "The prompt parameter `none` must only be used as a single value",
            ));
        }
        if prompt == oidc::PROMPT_LOGIN {
            request.max_age = Some(0);
        }
    }
    Ok(())
}

/// `op.ValidateAuthReqResponseType`.
fn validate_response_type(request: &AuthRequest, client: &impl Client) -> Result<(), Error> {
    if request.response_type.0.is_empty() {
        return Err(invalid_request(
            "The response type is missing in your request.",
        ));
    }
    if !client.response_types().contains(&request.response_type) {
        return Err(
            new_error(ErrorType::UnauthorizedClient).with_description(format!(
                "The requested response type is missing in the client configuration. {CONTACT}"
            )),
        );
    }
    Ok(())
}
