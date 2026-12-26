use sha2::{Digest, Sha256};

use super::utils::{from_json_text, one_second_longer, to_json_text};
use super::{
    RDB_OIDC_OP_REQUEST_TRUE, RDB_PREFIX_OIDC_OP_REQUEST,
    RDB_PREFIX_OIDC_OP_REQUEST_CALLBACK_SECRET, RDB_PREFIX_OIDC_OP_REQUEST_CHALLENGE,
    RDB_PREFIX_OIDC_OP_REQUEST_IS_AUTH, RDB_PREFIX_SEPARATOR, rdb,
};
use crate::db::{rdb_del, rdb_del_existing, rdb_get, rdb_set, rdb_set_nx};
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::{Duration, Slice, Time};
use crate::oidc::language::Tag;
use crate::oidc::oidc::{
    AuthRequest, CodeChallenge, PROMPT_CONSENT, PROMPT_LOGIN, PROMPT_NONE, PROMPT_SELECT_ACCOUNT,
    RESPONSE_TYPE_CODE, ResponseMode, ResponseType, SCOPE_OFFLINE_ACCESS, SCOPE_OPEN_ID,
};
use crate::types::EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION;
use crate::utils::gen_random_string;

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OIDCAuthRequest {
        pub id: String => ID json: "id" bson: "id";
        pub client_id: String => ClientID json: "client_id" bson: "client_id";

        pub creation_date: Time => CreationDate json: "create_time" bson: "create_time";

        pub subject: String => Subject json: "sub" bson: "sub";
        pub acr: String => ACR json: "acr" bson: "acr";
        pub amr: Slice<String> => AMR json: "amr" bson: "amr";
        pub audience: Slice<String> => Audience json: "aud" bson: "aud";
        pub auth_time: Time => AuthTime json: "auth_time" bson: "auth_time";

        pub scopes: Slice<String> => Scopes json: "scope" bson: "scope";

        pub state: String => State json: "state" bson: "state";

        pub code_challenge: Option<CodeChallenge> => CodeChallenge
            json: "challenges" bson: "challenges";
        pub nonce: String => Nonce json: "nonce" bson: "nonce";

        pub redirect_uri: String => RedirectURI json: "uri" bson: "uri";

        pub response_mode: ResponseMode => ResponseMode json: "mode" bson: "mode";
        pub response_type: ResponseType => ResponseType json: "type" bson: "type";

        pub is_auth: bool => IsAuth json: "done" bson: "done";

        pub prompt: Slice<String> => Prompt json: "prompt" bson: "prompt";
        pub ui_locales: Slice<Tag> => UiLocales json: "locale" bson: "locale";
        pub login_hint: String => LoginHint json: "login_hint" bson: "login_hint";
        pub max_auth_age: Duration => MaxAuthAge json: "max_auth_age" bson: "max_auth_age";
        pub username: String => Username json: "username" bson: "username";
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OIDCAuthRequestIsAuthInfo {
        pub subject: String => Subject json: "sub" bson: "sub";
        pub auth_time: Time => AuthTime json: "auth_time" bson: "auth_time";
    }
}

impl OIDCAuthRequest {
    pub fn new_by_username(username: &str, client_id: &str) -> Self {
        OIDCAuthRequest {
            creation_date: Time::now(),
            client_id: client_id.to_string(),
            subject: username.to_string(),
            username: username.to_string(),
            // The client itself: introspection only accepts tokens whose audience contains the
            // requesting client.
            audience: vec![client_id.to_string()].into(),
            auth_time: Time::now(),
            scopes: vec![SCOPE_OPEN_ID.to_string(), SCOPE_OFFLINE_ACCESS.to_string()].into(),
            // ResponseType code + offline_access is required by op.CreateAccessToken
            // to issue a refresh token.
            response_type: RESPONSE_TYPE_CODE.into(),
            ..Default::default()
        }
    }

    pub fn new(auth_req: &AuthRequest, username: &str) -> Self {
        let code_challenge = (!auth_req.code_challenge.is_empty()).then(|| CodeChallenge {
            challenge: auth_req.code_challenge.clone(),
            method: auth_req.code_challenge_method.clone(),
        });
        OIDCAuthRequest {
            creation_date: Time::now(),
            client_id: auth_req.client_id.clone(),
            redirect_uri: auth_req.redirect_uri.clone(),
            state: auth_req.state.clone(),
            prompt: prompt_to_internal(&auth_req.prompt),
            ui_locales: auth_req.ui_locales.clone(),
            login_hint: auth_req.login_hint.clone(),
            max_auth_age: max_age_to_internal(auth_req.max_age),
            subject: username.to_string(),
            username: username.to_string(),
            audience: vec![auth_req.client_id.clone()].into(),
            scopes: auth_req.scopes.clone(),
            response_type: auth_req.response_type.clone(),
            response_mode: auth_req.response_mode.clone(),
            nonce: auth_req.nonce.clone(),
            code_challenge,
            ..Default::default()
        }
    }
}

pub async fn save_auth_request(auth_req: &OIDCAuthRequest) -> Result<()> {
    let value = to_json_text(auth_req)?;
    let expire = EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION.get();

    // ensure that the challenge is unique (the challenge is optional without PKCE).
    if let Some(code_challenge) = &auth_req.code_challenge {
        rdb_set_nx(
            rdb(),
            &challenge_key(&code_challenge.challenge),
            RDB_OIDC_OP_REQUEST_TRUE,
            one_second_longer(expire),
        )
        .await?;
    }

    rdb_set_nx(rdb(), &auth_request_key(&auth_req.id), &value, expire).await
}

/// Marks the auth request as logged in by username and
/// returns the one-time secret that the auth callback must present.
///
/// The OP callback only checks that the auth request is done, so without the
/// secret anyone who knows the auth request id (e.g. whoever started the auth
/// request and sent the login link to the victim) could fetch the code.
pub async fn set_auth_request_is_auth(auth_req_id: &str, username: &str) -> Result<String> {
    let info = to_json_text(&OIDCAuthRequestIsAuthInfo {
        subject: username.to_string(),
        auth_time: Time::now(),
    })?;
    let expire = EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION.get();
    // SetNX: an auth request that is already logged in must not be re-bound to another user.
    rdb_set_nx(rdb(), &is_auth_key(auth_req_id), &info, expire).await?;

    let callback_secret = gen_random_string();
    let key = callback_secret_key(auth_req_id, &callback_secret);
    rdb_set(rdb(), &key, RDB_OIDC_OP_REQUEST_TRUE, expire).await?;
    Ok(callback_secret)
}

/// Reports whether callback_secret is the secret issued for auth_req_id, and makes it unusable
/// afterwards.
pub async fn consume_auth_request_callback_secret(
    auth_req_id: &str,
    callback_secret: &str,
) -> Result<bool> {
    if auth_req_id.is_empty() || callback_secret.is_empty() {
        return Ok(false);
    }
    rdb_del_existing(rdb(), &callback_secret_key(auth_req_id, callback_secret)).await
}

fn auth_request_key(request_id: &str) -> String {
    format!("{RDB_PREFIX_OIDC_OP_REQUEST}{request_id}")
}

fn challenge_key(challenge: &str) -> String {
    format!("{RDB_PREFIX_OIDC_OP_REQUEST_CHALLENGE}{challenge}")
}

fn is_auth_key(auth_req_id: &str) -> String {
    format!("{RDB_PREFIX_OIDC_OP_REQUEST_IS_AUTH}{auth_req_id}")
}

fn callback_secret_key(auth_req_id: &str, callback_secret: &str) -> String {
    let hash = Sha256::digest(callback_secret);
    let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    format!("{RDB_PREFIX_OIDC_OP_REQUEST_CALLBACK_SECRET}{auth_req_id}{RDB_PREFIX_SEPARATOR}{hash}")
}

/// Drops the prompts that are not known. The result is never nil.
pub fn prompt_to_internal(oidc_prompt: &[String]) -> Slice<String> {
    let known = [
        PROMPT_NONE,
        PROMPT_LOGIN,
        PROMPT_CONSENT,
        PROMPT_SELECT_ACCOUNT,
    ];
    let prompts = oidc_prompt.iter();
    prompts
        .filter(|prompt| known.contains(&prompt.as_str()))
        .cloned()
        .collect()
}

pub fn max_age_to_internal(max_age: Option<usize>) -> Duration {
    Duration::from_secs(max_age.unwrap_or(0) as i64)
}

/// The methods of `op.AuthRequest`.
impl OIDCAuthRequest {
    pub async fn done(&mut self) -> bool {
        self.is_auth || (self.fill_auth_info().await.is_ok() && self.is_auth)
    }

    async fn fill_auth_info(&mut self) -> Result<()> {
        let value = rdb_get(rdb(), &is_auth_key(&self.id)).await?;
        if value.is_empty() {
            return Ok(());
        }
        let info: Option<OIDCAuthRequestIsAuthInfo> = from_json_text(&value)?;
        let Some(info) = info else {
            panic!(
                "the login of the auth request {:?} is stored as null",
                self.id
            );
        };

        // cache self.is_auth
        self.is_auth = true;
        self.subject = info.subject;
        self.auth_time = info.auth_time;
        Ok(())
    }

    pub fn get_acr(&self) -> &str {
        &self.acr
    }

    pub fn get_amr(&self) -> &Slice<String> {
        &self.amr
    }

    pub fn get_audience(&self) -> &Slice<String> {
        &self.audience
    }

    /// The zero time before the login.
    pub async fn get_auth_time(&mut self) -> Time {
        if self.auth_time == Time::default() && self.fill_auth_info().await.is_err() {
            return Time::default();
        }
        self.auth_time
    }

    pub fn get_client_id(&self) -> &str {
        &self.client_id
    }

    pub fn get_code_challenge(&self) -> Option<&CodeChallenge> {
        self.code_challenge.as_ref()
    }

    pub fn get_id(&self) -> &str {
        &self.id
    }

    pub fn get_nonce(&self) -> &str {
        &self.nonce
    }

    pub fn get_redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    pub fn get_response_mode(&self) -> &ResponseMode {
        &self.response_mode
    }

    pub fn get_response_type(&self) -> &ResponseType {
        &self.response_type
    }

    pub fn get_scopes(&self) -> &Slice<String> {
        &self.scopes
    }

    pub fn get_state(&self) -> &str {
        &self.state
    }

    /// Empty before the login.
    pub async fn get_subject(&mut self) -> &str {
        if self.subject.is_empty() {
            // An error leaves the subject empty.
            let _ = self.fill_auth_info().await;
        }
        &self.subject
    }
}

/// Err: `db::ERR_REDIS_NIL` if not found.
pub async fn delete_oidc_auth_request(request_id: &str) -> Result<()> {
    let auth_request = get_oidc_auth_request_by_request_id(request_id).await?;
    rdb_del(rdb(), &auth_request_key(request_id)).await?;

    if let Some(code_challenge) = auth_request.code_challenge {
        let _ = rdb_del(rdb(), &challenge_key(&code_challenge.challenge)).await;
    }
    Ok(())
}

/// Err: `db::ERR_REDIS_NIL` if not found.
pub async fn get_oidc_auth_request_by_request_id(request_id: &str) -> Result<OIDCAuthRequest> {
    from_json_text(&rdb_get(rdb(), &auth_request_key(request_id)).await?)
}
