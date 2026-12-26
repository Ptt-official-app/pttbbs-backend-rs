use axum::http::StatusCode;

use super::auth_request::is_registered;
use super::environment::Environment;
use super::error::{default_to_server_error, log, request_error};
use super::form::FormRequest;
use super::provider::Provider;
use super::response::{self, Response};
use super::schema::Fields;
use super::storage::{Client, Storage};
use super::url::Url;
use crate::oidc::oidc::{Error, ErrorType, new_error};

struct Session {
    client_id: String,
    redirect_uri: String,
}

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.EndSession`.
    pub(super) async fn end_session(&self, request: &FormRequest) -> Response {
        let form = request.parse();
        if let Some(error) = form.error {
            let error = new_error(ErrorType::InvalidRequest)
                .with_description("error parsing form")
                .with_parent(error);
            log("end session", &error);
            return response::text_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string());
        }
        let session = match self.validate_end_session(&Fields::new(&form)).await {
            Ok(session) => session,
            Err(error) => return request_error(error),
        };
        match self.storage.terminate_session("", &session.client_id).await {
            Ok(()) => response::redirect(&request.parts, &session.redirect_uri),
            Err(error) => {
                request_error(default_to_server_error(error, "error terminating session"))
            }
        }
    }

    /// `op.ValidateEndSessionRequest`. The user ID could only come from an `id_token_hint`, but no
    /// hint is valid: the verifier does not allow EdDSA, with which this provider signs.
    async fn validate_end_session(&self, fields: &Fields<'_>) -> Result<Session, Error> {
        if !fields.text("id_token_hint").is_empty() {
            return Err(
                new_error(ErrorType::InvalidRequest).with_description("id_token_hint invalid")
            );
        }
        let mut session = Session {
            client_id: String::new(),
            redirect_uri: self.default_logout_redirect_uri.clone(),
        };
        let client_id = fields.text("client_id");
        if !client_id.is_empty() {
            let client = self
                .storage
                .get_client_by_client_id(&client_id)
                .await
                .map_err(|error| default_to_server_error(error, ""))?;
            session.client_id = client.id().to_string();
            let redirect_uri = fields.text("post_logout_redirect_uri");
            if !redirect_uri.is_empty() {
                let registered = client.post_logout_redirect_uris();
                if !is_registered(&client, registered, &redirect_uri) {
                    return Err(new_error(ErrorType::InvalidRequest)
                        .with_description("post_logout_redirect_uri invalid"));
                }
                session.redirect_uri = redirect_uri;
            }
        }
        let state = fields.text("state");
        if !state.is_empty() {
            let mut url = Url::parse(&session.redirect_uri)
                .map_err(|error| new_error(ErrorType::ServerError).with_parent(error))?;
            url.add_query([("state".to_string(), vec![state])].into());
            session.redirect_uri = url.to_string();
        }
        Ok(session)
    }
}
