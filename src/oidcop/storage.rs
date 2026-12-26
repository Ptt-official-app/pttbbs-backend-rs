use uuid::Uuid;

use super::op::storage::{
    self, JsonWebKey, JwtTokenRequest, SigningKey, StorageError, TokenRequest,
};
use super::utils::get_info_from_request;
use super::{ERR_INVALID_TOKEN, load_signing_key};
use crate::gocompat::error::Error;
use crate::gocompat::{Slice, Time};
use crate::oidc::oidc::claims::SpaceDelimitedArray;
use crate::oidc::oidc::introspection::IntrospectionResponse;
use crate::oidc::oidc::userinfo::{Locale, UserInfo};
use crate::oidc::oidc::{
    self, ErrorType, PROMPT_NONE, SCOPE_EMAIL, SCOPE_OPEN_ID, SCOPE_PROFILE, new_error,
};
use crate::schema::{
    self, Client, OIDCAccessToken, OIDCAuthRequest, OIDCRefreshToken, OIDCRefreshTokenRequest,
};
use crate::types::{
    ACCESS_TOKEN_EXPIRE_TS_DURATION, OIDC_OP_SIGNING_KEY_FILE, REFRESH_TOKEN_EXPIRE_TS_DURATION,
};

const SIGNING_KEY_ID: &str = "key_id";

pub struct Storage {
    /// used for access-token jwt signing.
    pub(super) signing_key: SigningKey,
}

impl Storage {
    pub fn new() -> crate::gocompat::error::Result<Self> {
        let file = OIDC_OP_SIGNING_KEY_FILE.get();
        if !file.is_empty() {
            let signing_key = load_signing_key(SIGNING_KEY_ID, &file)?;
            return Ok(Storage { signing_key });
        }

        // dev fallback: tokens signed by the previous process can no longer be verified after a
        // restart.
        tracing::warn!(
            "oidcop.NewStorage: OIDC_OP_SIGNING_KEY_FILE is not set, generating a random signing key"
        );
        let mut seed = [0; ed25519_dalek::SECRET_KEY_LENGTH];
        rand::fill(&mut seed);
        Ok(Storage {
            signing_key: SigningKey {
                id: SIGNING_KEY_ID.to_string(),
                key: ed25519_dalek::SigningKey::from_bytes(&seed),
            },
        })
    }

    async fn create_refresh_token(
        &self,
        access_token: OIDCAccessToken,
        amr: Slice<String>,
        auth_time: Time,
    ) -> storage::Result<String> {
        let refresh_token = OIDCRefreshToken {
            id: access_token.refresh_token_id.clone(),
            token: access_token.refresh_token_id,
            auth_time,
            amr,
            application_id: access_token.application_id,
            subject: access_token.subject,
            audience: access_token.audience,
            expiration: Time::now() + REFRESH_TOKEN_EXPIRE_TS_DURATION.get(),
            scopes: access_token.scopes,
            access_token: access_token.id,
        };
        schema::set_oidc_refresh_token(&refresh_token).await?;
        Ok(refresh_token.token)
    }

    pub(super) async fn access_token(
        &self,
        application_id: &str,
        refresh_token_id: &str,
        subject: String,
        audience: Slice<String>,
        scopes: Slice<String>,
    ) -> storage::Result<OIDCAccessToken> {
        let access_token = OIDCAccessToken {
            id: Uuid::new_v4().to_string(),
            application_id: application_id.to_string(),
            refresh_token_id: refresh_token_id.to_string(),
            subject,
            audience,
            expiration: Time::now() + ACCESS_TOKEN_EXPIRE_TS_DURATION.get(),
            scopes,
        };
        schema::set_oidc_access_token(&access_token).await?;
        Ok(access_token)
    }

    pub(super) async fn renew_refresh_token(
        &self,
        current_refresh_token: &str,
        new_refresh_token: &str,
        new_access_token: &str,
    ) -> storage::Result<()> {
        // get and delete the refresh token in one step: a refresh token can be exchanged only once.
        let mut refresh_token = schema::consume_oidc_refresh_token(current_refresh_token).await?;

        // the access token which was issued based on this refresh token
        schema::delete_oidc_access_token(&refresh_token.access_token).await?;

        if refresh_token.expiration < Time::now() {
            return Err(ERR_INVALID_TOKEN.into());
        }

        refresh_token.token = new_refresh_token.to_string();
        refresh_token.id = new_refresh_token.to_string();
        refresh_token.expiration = Time::now() + REFRESH_TOKEN_EXPIRE_TS_DURATION.get();
        refresh_token.access_token = new_access_token.to_string();
        schema::set_oidc_refresh_token(&refresh_token).await?;
        Ok(())
    }

    pub async fn set_introspection_from_token(
        &self,
        introspection: &mut IntrospectionResponse,
        token_id: &str,
        subject: &str,
        client_id: &str,
    ) -> storage::Result<()> {
        let access_token = stored_access_token(token_id).await?;

        introspection.expiration = access_token.expiration.into();
        if access_token.expiration < Time::now() {
            return Err(ERR_INVALID_TOKEN.into());
        }

        // check if the client is part of the requested audience
        if !access_token.audience.iter().any(|aud| aud == client_id) {
            return Err(Error::new("token is not valid for this client").into());
        }
        let mut user_info = UserInfo::default();
        self.set_userinfo(&mut user_info, subject, &access_token.scopes)
            .await?;
        introspection.set_user_info(user_info);
        introspection.scope = SpaceDelimitedArray(access_token.scopes);
        introspection.client_id = access_token.application_id;
        Ok(())
    }

    /// Fills user_info for the token subject.
    /// The subject of the tokens issued by this OP is the username (see
    /// `OIDCAuthRequest::new_by_username`), not the user-id.
    async fn set_userinfo(
        &self,
        user_info: &mut UserInfo,
        subject: &str,
        scopes: &[String],
    ) -> storage::Result<()> {
        let user_username = schema::get_user_username_by_username(subject).await?;
        let user_id = user_username.ok_or(schema::ERR_NOT_FOUND)?.user_id;
        let user_email = schema::get_user_email_by_user_id(&user_id).await?;
        let user_email = user_email.ok_or(schema::ERR_NOT_FOUND)?;
        // Only an error if the profile is asked for.
        let user_profile = schema::get_user_profile(&user_id).await;

        for scope in scopes {
            match scope.as_str() {
                SCOPE_OPEN_ID => user_info.subject = subject.to_string(),
                SCOPE_EMAIL => {
                    user_info.email = user_email.email.clone();
                    user_info.email_verified = true;
                }
                SCOPE_PROFILE => {
                    let profile = user_profile.clone()?;
                    user_info.preferred_username = profile.username;
                    user_info.name = format!("{} {}", profile.given_name, profile.family_name);
                    user_info.family_name = profile.family_name;
                    user_info.given_name = profile.given_name;
                    user_info.locale = Some(Locale(profile.locale));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

async fn stored_access_token(token_id: &str) -> storage::Result<OIDCAccessToken> {
    let access_token = schema::get_oidc_access_token(token_id).await?;
    Ok(access_token.unwrap_or_else(|| panic!("the access token is stored as null")))
}

fn not_issued_for_this_client() -> oidc::Error {
    new_error(ErrorType::InvalidClient).with_description("token was not issued for this client")
}

impl storage::Storage for Storage {
    type Client = Client;
    type AuthRequest = OIDCAuthRequest;
    type RefreshTokenRequest = OIDCRefreshTokenRequest;

    fn signing_key(&self) -> &SigningKey {
        &self.signing_key
    }

    async fn client_credentials(
        &self,
        client_id: &str,
        _client_secret: &str,
    ) -> storage::Result<Client> {
        self.get_client_by_client_id(client_id).await
    }

    async fn client_credentials_token_request(
        &self,
        client_id: &str,
        scopes: Slice<String>,
    ) -> storage::Result<JwtTokenRequest> {
        let client = schema::get_client(client_id).await?;
        Ok(JwtTokenRequest {
            subject: client.client_id,
            audience: vec![client_id.to_string()].into(),
            scopes,
        })
    }

    async fn auth_request_by_code(&self, code: &str) -> storage::Result<OIDCAuthRequest> {
        let request_id = schema::consume_oidc_code(code).await?;
        self.auth_request_by_id(&request_id).await
    }

    async fn auth_request_by_id(&self, request_id: &str) -> storage::Result<OIDCAuthRequest> {
        Ok(schema::get_oidc_auth_request_by_request_id(request_id).await?)
    }

    async fn authorize_client_id_secret(
        &self,
        client_id: &str,
        _client_secret: &str,
    ) -> storage::Result<()> {
        schema::get_client(client_id).await?;
        Ok(())
    }

    async fn create_access_and_refresh_tokens(
        &self,
        mut request: storage::StorageTokenRequest<'_, Self>,
        current_refresh_token: &str,
    ) -> storage::Result<(String, String, Time)> {
        // Before the subject, which may load the login into the request.
        let (application_id, auth_time, amr) = get_info_from_request(&request);

        let new_refresh_token = Uuid::new_v4().to_string();
        let subject = request.subject().await;
        let audience = request.audience().clone();
        let scopes = request.scopes().clone();
        let access_token = self
            .access_token(
                &application_id,
                &new_refresh_token,
                subject,
                audience,
                scopes,
            )
            .await?;
        let access_token_id = access_token.id.clone();
        let expiration = access_token.expiration;

        if current_refresh_token.is_empty() {
            let refresh_token = self
                .create_refresh_token(access_token, amr, auth_time)
                .await?;
            return Ok((access_token_id, refresh_token, expiration));
        }

        let renewed = self
            .renew_refresh_token(current_refresh_token, &new_refresh_token, &access_token_id)
            .await;
        if let Err(error) = renewed {
            // the refresh token was already rotated (or is invalid): do not leave the new access
            // token behind.
            let _ = schema::delete_oidc_access_token(&access_token_id).await;
            return Err(error);
        }
        Ok((access_token_id, new_refresh_token, expiration))
    }

    async fn create_access_token(
        &self,
        mut request: storage::StorageTokenRequest<'_, Self>,
    ) -> storage::Result<(String, Time)> {
        // if authenticated for an app (auth code / implicit flow) we must save the client_id to
        // the token
        let client_id = match &request {
            TokenRequest::Auth(request) => request.client_id.clone(),
            TokenRequest::Refresh(_) | TokenRequest::Jwt(_) => String::new(),
        };
        let subject = request.subject().await;
        let audience = request.audience().clone();
        let scopes = request.scopes().clone();
        let token = self
            .access_token(&client_id, "", subject, audience, scopes)
            .await?;
        Ok((token.id, token.expiration))
    }

    async fn create_auth_request(
        &self,
        auth_req: &oidc::AuthRequest,
        username: &str,
    ) -> storage::Result<OIDCAuthRequest> {
        if *auth_req.prompt == [PROMPT_NONE] {
            // With prompt=none, there is no way for the user to log in
            // so return error right away.
            return Err(new_error(ErrorType::LoginRequired).into());
        }

        let mut request = OIDCAuthRequest::new(auth_req, username);
        request.id = Uuid::new_v4().to_string();
        schema::save_auth_request(&request).await?;
        Ok(request)
    }

    async fn delete_auth_request(&self, request_id: &str) -> storage::Result<()> {
        // the code was already consumed in auth_request_by_code.
        Ok(schema::delete_oidc_auth_request(request_id).await?)
    }

    async fn get_client_by_client_id(&self, client_id: &str) -> storage::Result<Client> {
        Ok(schema::get_client(client_id).await?)
    }

    async fn get_key_by_id_and_client_id(
        &self,
        key_id: &str,
        client_id: &str,
    ) -> storage::Result<JsonWebKey> {
        let key = schema::get_oidc_key(client_id, key_id).await?.key;
        Ok(JsonWebKey {
            key_id: key_id.to_string(),
            key: key.ok_or(schema::ERR_NOT_FOUND)?.into_vec(),
        })
    }

    async fn get_refresh_token_info(
        &self,
        client_id: &str,
        token: &str,
    ) -> storage::Result<(String, String)> {
        let refresh_token = schema::get_oidc_refresh_token(token).await?;
        if refresh_token.application_id != client_id {
            return Err(StorageError::InvalidRefreshToken);
        }
        Ok((refresh_token.subject, refresh_token.id))
    }

    async fn revoke_token(
        &self,
        token_or_token_id: &str,
        _user_id: &str,
        client_id: &str,
    ) -> Result<(), oidc::Error> {
        let server_error = |_| new_error(ErrorType::ServerError);

        if let Ok(access_token) = stored_access_token(token_or_token_id).await {
            if access_token.application_id != client_id {
                return Err(not_issued_for_this_client());
            }
            return schema::delete_oidc_access_token(token_or_token_id)
                .await
                .map_err(server_error);
        }

        let Ok(refresh_token) = schema::get_oidc_refresh_token(token_or_token_id).await else {
            // if the token is neither an access nor a refresh token, just ignore it, the expected
            // behavior of being not valid (anymore) is achieved
            return Ok(());
        };
        if refresh_token.application_id != client_id {
            return Err(not_issued_for_this_client());
        }

        schema::delete_oidc_refresh_token(token_or_token_id)
            .await
            .map_err(server_error)?;
        // if it is a refresh token, we will have to remove the access token as well
        schema::delete_oidc_access_token(&refresh_token.access_token)
            .await
            .map_err(server_error)
    }

    async fn save_auth_code(&self, id: &str, code: &str) -> storage::Result<()> {
        Ok(schema::save_oidc_code(id, code).await?)
    }

    async fn set_userinfo_from_token(
        &self,
        user_info: &mut UserInfo,
        token_id: &str,
        _subject: &str,
        _origin: &str,
    ) -> storage::Result<()> {
        let token = stored_access_token(token_id).await?;
        if token.expiration < Time::now() {
            return Err(ERR_INVALID_TOKEN.into());
        }
        self.set_userinfo(user_info, &token.subject, &token.scopes)
            .await
    }

    async fn terminate_session(&self, username: &str, client_id: &str) -> storage::Result<()> {
        let tokens =
            schema::get_oidc_access_tokens_by_subject_and_client_id(username, client_id).await?;

        let mut result = Ok(());
        for token in tokens {
            let access_token = schema::delete_oidc_access_token(&token.id).await;
            let refresh_token = schema::delete_oidc_refresh_token(&token.refresh_token_id).await;
            // The last error is returned.
            result = refresh_token.and(access_token).and(result);
        }
        Ok(result?)
    }

    async fn token_request_by_refresh_token(
        &self,
        refresh_token_id: &str,
    ) -> storage::Result<OIDCRefreshTokenRequest> {
        let refresh_token = schema::get_oidc_refresh_token(refresh_token_id).await?;
        Ok(OIDCRefreshTokenRequest::new(refresh_token))
    }
}
