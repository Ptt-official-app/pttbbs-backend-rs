//! What the provider needs in tests: the clock, the random numbers and the storage in memory that
//! `tools/oidc` has too.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

use super::environment::Environment;
use super::storage::*;
use crate::gocompat::time::{Duration, Time};
use crate::gocompat::{self, GoValue, Slice};
use crate::oidc::language::Tag;
use crate::oidc::oidc::userinfo::{Locale, UserInfo};
use crate::oidc::oidc::{self, CodeChallenge, ErrorType, GrantType, ResponseMode, ResponseType};
use crate::oidc::op::{AccessTokenType, ApplicationType};

pub const USER: &str = "SYSOP";
const ACCESS_TOKEN_LIFETIME: i64 = 24 * 60 * 60;
const REFRESH_TOKEN_LIFETIME: i64 = 240 * 60 * 60;

const ERR_NOT_FOUND: gocompat::Error = gocompat::Error::new("not found");
const ERR_INVALID_TOKEN: gocompat::Error = gocompat::Error::new("invalid token");

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn after(time: Time, seconds: i64) -> Time {
    Time::from_unix(seconds, time.unix_nano())
}

#[derive(Default)]
struct Source {
    now: Time,
    random: Vec<u8>,
}

/// Returns the time and the random numbers that the test sets.
#[derive(Clone, Default)]
pub struct TestEnvironment(Arc<Mutex<Source>>);

impl TestEnvironment {
    pub fn set(&self, now: Time, random: Vec<u8>) {
        *lock(&self.0) = Source { now, random };
    }
}

impl Environment for TestEnvironment {
    fn now(&self) -> Time {
        lock(&self.0).now
    }

    fn fill_random(&self, out: &mut [u8]) {
        let random = &mut lock(&self.0).random;
        out.copy_from_slice(&random.drain(..out.len()).collect::<Vec<u8>>());
    }
}

#[derive(Clone)]
pub struct TestClient {
    id: String,
    application_type: ApplicationType,
    access_token_type: AccessTokenType,
    redirect_uris: Vec<String>,
    post_logout_redirect_uris: Vec<String>,
    response_types: Vec<ResponseType>,
    grant_types: Vec<GrantType>,
}

fn texts(value: &Value) -> Vec<String> {
    let items = value.as_array().into_iter().flatten();
    items.map(|item| text(item).to_string()).collect()
}

pub fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("{value}"))
}

impl TestClient {
    fn from_fixture(client: &Value) -> Self {
        TestClient {
            id: text(&client["id"]).to_string(),
            application_type: match text(&client["application_type"]) {
                "web" => ApplicationType(0),
                "user_agent" => ApplicationType(1),
                "native" => ApplicationType(2),
                other => panic!("{other}"),
            },
            access_token_type: match text(&client["access_token_type"]) {
                "bearer" => AccessTokenType(0),
                "JWT" => AccessTokenType(1),
                other => panic!("{other}"),
            },
            redirect_uris: texts(&client["redirect_uris"]),
            post_logout_redirect_uris: texts(&client["post_logout_redirect_uris"]),
            response_types: texts(&client["response_types"])
                .into_iter()
                .map(ResponseType)
                .collect(),
            grant_types: texts(&client["grant_types"])
                .into_iter()
                .map(GrantType)
                .collect(),
        }
    }
}

impl Client for TestClient {
    fn id(&self) -> &str {
        &self.id
    }

    fn application_type(&self) -> ApplicationType {
        self.application_type
    }

    fn access_token_type(&self) -> AccessTokenType {
        self.access_token_type
    }

    fn redirect_uris(&self) -> &[String] {
        &self.redirect_uris
    }

    fn post_logout_redirect_uris(&self) -> &[String] {
        &self.post_logout_redirect_uris
    }

    fn response_types(&self) -> &[ResponseType] {
        &self.response_types
    }

    fn grant_types(&self) -> &[GrantType] {
        &self.grant_types
    }

    fn login_url(&self, auth_request_id: &str) -> String {
        format!("http://localhost:5173/login?authRequestID={auth_request_id}")
    }

    fn id_token_lifetime(&self) -> Duration {
        Duration::from_secs(ACCESS_TOKEN_LIFETIME)
    }
}

#[derive(Clone)]
pub struct TestAuthRequest {
    request: oidc::AuthRequest,
    id: String,
    subject: String,
    amr: Slice<String>,
    audience: Slice<String>,
    code_challenge: Option<CodeChallenge>,
    auth_time: Time,
    done: bool,
}

impl AuthRequest for TestAuthRequest {
    fn id(&self) -> &str {
        &self.id
    }

    fn acr(&self) -> &str {
        ""
    }

    fn amr(&self) -> &Slice<String> {
        &self.amr
    }

    fn audience(&self) -> &Slice<String> {
        &self.audience
    }

    fn client_id(&self) -> &str {
        &self.request.client_id
    }

    fn code_challenge(&self) -> Option<&CodeChallenge> {
        self.code_challenge.as_ref()
    }

    fn nonce(&self) -> &str {
        &self.request.nonce
    }

    fn redirect_uri(&self) -> &str {
        &self.request.redirect_uri
    }

    fn response_type(&self) -> &ResponseType {
        &self.request.response_type
    }

    fn response_mode(&self) -> &ResponseMode {
        &self.request.response_mode
    }

    fn scopes(&self) -> &Slice<String> {
        &self.request.scopes
    }

    fn state(&self) -> &str {
        &self.request.state
    }

    async fn auth_time(&mut self) -> Time {
        self.auth_time
    }

    async fn subject(&mut self) -> String {
        self.subject.clone()
    }

    async fn done(&mut self) -> bool {
        self.done
    }
}

struct AccessToken {
    client_id: String,
    subject: String,
    refresh_token: String,
    expiration: Time,
    scopes: Slice<String>,
}

#[derive(Clone, Default)]
pub struct RefreshToken {
    client_id: String,
    subject: String,
    access_token: String,
    auth_time: Time,
    expiration: Time,
    amr: Slice<String>,
    audience: Slice<String>,
    scopes: Slice<String>,
}

impl RefreshTokenRequest for RefreshToken {
    fn amr(&self) -> &Slice<String> {
        &self.amr
    }

    fn audience(&self) -> &Slice<String> {
        &self.audience
    }

    fn auth_time(&self) -> Time {
        self.auth_time
    }

    fn client_id(&self) -> &str {
        &self.client_id
    }

    fn scopes(&self) -> &Slice<String> {
        &self.scopes
    }

    fn subject(&self) -> &str {
        &self.subject
    }

    fn set_current_scopes(&mut self, scopes: Slice<String>) {
        self.scopes = scopes;
    }
}

#[derive(Default)]
struct State {
    requests: HashMap<String, TestAuthRequest>,
    codes: HashMap<String, String>,
    access_tokens: HashMap<String, AccessToken>,
    refresh_tokens: HashMap<String, RefreshToken>,
    last_id: HashMap<&'static str, usize>,
    calls: Vec<Value>,
    failures: BTreeMap<String, String>,
}

impl State {
    /// Logs the call, and returns the error that the test wants from it.
    fn call(&mut self, method: &str, args: &[Value]) -> std::result::Result<(), gocompat::Error> {
        let mut call = vec![json!(method)];
        call.extend_from_slice(args);
        self.calls.push(Value::Array(call));
        match self.failures.get(method) {
            Some(text) => Err(gocompat::Error::from_display(text)),
            None => Ok(()),
        }
    }

    fn next_id(&mut self, kind: &'static str) -> String {
        let last = self.last_id.entry(kind).or_default();
        *last += 1;
        format!("{kind}-{last}")
    }
}

pub struct TestStorage {
    environment: TestEnvironment,
    signing_key: SigningKey,
    client_key: JsonWebKey,
    clients: HashMap<String, TestClient>,
    state: Mutex<State>,
}

pub fn go_json(value: &dyn GoValue) -> Value {
    serde_json::from_slice(&gocompat::json::to_vec(value).unwrap()).unwrap()
}

pub fn unhex(text: &str) -> Vec<u8> {
    let digits = text.as_bytes().chunks(2);
    digits
        .map(|digits| u8::from_str_radix(std::str::from_utf8(digits).unwrap(), 16).unwrap())
        .collect()
}

/// A key made from the 32 bytes that a fixture gives in hexadecimal.
fn key(seed: &Value) -> ed25519_dalek::SigningKey {
    ed25519_dalek::SigningKey::from_bytes(&unhex(text(seed)).try_into().unwrap())
}

async fn describe(
    request: &mut TokenRequest<'_, TestAuthRequest, RefreshToken>,
) -> (Value, String) {
    let mut described = json!({
        "subject": request.subject().await,
        "audience": go_json(request.audience()),
        "scopes": go_json(request.scopes()),
    });
    let (kind, client_id) = match request {
        TokenRequest::Auth(request) => ("auth", request.client_id().to_string()),
        TokenRequest::Refresh(request) => ("refresh", request.client_id.clone()),
        TokenRequest::Jwt(_) => ("jwt", String::new()),
    };
    described["type"] = json!(kind);
    if kind != "jwt" {
        described["client_id"] = json!(client_id);
    }
    (described, client_id)
}

impl TestStorage {
    pub fn new(environment: TestEnvironment) -> Self {
        let fixture = std::fs::read("tests/fixtures/oidc/clients.json").unwrap();
        let fixture: Value = serde_json::from_slice(&fixture).unwrap();
        let clients = fixture["clients"].as_array().unwrap().iter();
        TestStorage {
            environment,
            signing_key: SigningKey {
                id: text(&fixture["signing_key_id"]).to_string(),
                key: key(&fixture["signing_key_seed"]),
            },
            client_key: JsonWebKey {
                key_id: text(&fixture["client_key_id"]).to_string(),
                key: key(&fixture["client_key_seed"])
                    .verifying_key()
                    .to_bytes()
                    .to_vec(),
            },
            clients: clients
                .map(TestClient::from_fixture)
                .map(|client| (client.id.clone(), client))
                .collect(),
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// What the login page does.
    pub fn log_in(&self, auth_request_id: &str) {
        let mut state = self.state();
        let request = state.requests.get_mut(auth_request_id).unwrap();
        request.done = true;
        request.subject = USER.to_string();
        request.auth_time = self.environment.now();
    }

    pub fn add_code(&self, code: &str, auth_request_id: &str) {
        let (code, id) = (code.to_string(), auth_request_id.to_string());
        self.state().codes.insert(code, id);
    }

    pub fn set_failures(&self, failures: BTreeMap<String, String>) {
        self.state().failures = failures;
    }

    pub fn take_calls(&self) -> Vec<Value> {
        std::mem::take(&mut self.state().calls)
    }

    fn find_client(&self, id: &str) -> Result<TestClient> {
        Ok(self.clients.get(id).cloned().ok_or(ERR_NOT_FOUND)?)
    }

    fn insert_access_token(&self, state: &mut State, token: AccessToken) -> String {
        let id = state.next_id("access");
        state.access_tokens.insert(id.clone(), token);
        id
    }
}

impl Storage for TestStorage {
    type Client = TestClient;
    type AuthRequest = TestAuthRequest;
    type RefreshTokenRequest = RefreshToken;

    fn signing_key(&self) -> &SigningKey {
        &self.signing_key
    }

    async fn create_auth_request(
        &self,
        request: &oidc::AuthRequest,
        user_id: &str,
    ) -> Result<TestAuthRequest> {
        let mut state = self.state();
        let locales: Vec<String> = request.ui_locales.iter().map(ToString::to_string).collect();
        let described = json!({
            "scopes": request.scopes.join(" "),
            "response_type": request.response_type.0,
            "client_id": request.client_id,
            "redirect_uri": request.redirect_uri,
            "state": request.state,
            "nonce": request.nonce,
            "response_mode": request.response_mode.0,
            "display": request.display.0,
            "prompt": request.prompt.join(" "),
            "max_age": request.max_age,
            "ui_locales": locales,
            "id_token_hint": request.id_token_hint,
            "login_hint": request.login_hint,
            "acr_values": request.acr_values.join(" "),
            "code_challenge": request.code_challenge,
            "code_challenge_method": request.code_challenge_method.0,
            "request": request.request_param,
        });
        state.call("CreateAuthRequest", &[described, json!(user_id)])?;
        if request.prompt.len() == 1 && request.prompt[0] == "none" {
            return Err(oidc::new_error(ErrorType::LoginRequired).into());
        }
        let created = TestAuthRequest {
            request: request.clone(),
            id: state.next_id("request"),
            subject: user_id.to_string(),
            amr: Slice::default(),
            audience: vec![request.client_id.clone()].into(),
            code_challenge: (!request.code_challenge.is_empty()).then(|| CodeChallenge {
                challenge: request.code_challenge.clone(),
                method: request.code_challenge_method.clone(),
            }),
            auth_time: Time::default(),
            done: false,
        };
        state.requests.insert(created.id.clone(), created.clone());
        Ok(created)
    }

    async fn auth_request_by_id(&self, id: &str) -> Result<TestAuthRequest> {
        let mut state = self.state();
        state.call("AuthRequestByID", &[json!(id)])?;
        Ok(state.requests.get(id).cloned().ok_or(ERR_NOT_FOUND)?)
    }

    async fn auth_request_by_code(&self, code: &str) -> Result<TestAuthRequest> {
        let mut state = self.state();
        state.call("AuthRequestByCode", &[json!(code)])?;
        let id = state.codes.remove(code).ok_or(ERR_NOT_FOUND)?;
        Ok(state.requests.get(&id).cloned().ok_or(ERR_NOT_FOUND)?)
    }

    async fn save_auth_code(&self, id: &str, code: &str) -> Result<()> {
        let mut state = self.state();
        state.call("SaveAuthCode", &[json!(id), json!(code)])?;
        state.codes.insert(code.to_string(), id.to_string());
        Ok(())
    }

    async fn delete_auth_request(&self, id: &str) -> Result<()> {
        let mut state = self.state();
        state.call("DeleteAuthRequest", &[json!(id)])?;
        state.requests.remove(id);
        Ok(())
    }

    async fn create_access_token(
        &self,
        mut request: StorageTokenRequest<'_, Self>,
    ) -> Result<(String, Time)> {
        let (described, client_id) = describe(&mut request).await;
        let subject = request.subject().await;
        let mut state = self.state();
        state.call("CreateAccessToken", &[described])?;
        let expiration = after(self.environment.now(), ACCESS_TOKEN_LIFETIME);
        let is_auth_request = matches!(request, TokenRequest::Auth(_));
        let token = AccessToken {
            client_id: if is_auth_request {
                client_id
            } else {
                String::new()
            },
            subject,
            refresh_token: String::new(),
            expiration,
            scopes: request.scopes().clone(),
        };
        Ok((self.insert_access_token(&mut state, token), expiration))
    }

    async fn create_access_and_refresh_tokens(
        &self,
        mut request: StorageTokenRequest<'_, Self>,
        current_refresh_token: &str,
    ) -> Result<(String, String, Time)> {
        let (described, client_id) = describe(&mut request).await;
        let now = self.environment.now();
        let mut refresh = RefreshToken {
            client_id,
            subject: request.subject().await,
            auth_time: match &mut request {
                TokenRequest::Auth(request) => request.auth_time,
                TokenRequest::Refresh(request) => request.auth_time,
                TokenRequest::Jwt(_) => Time::default(),
            },
            expiration: after(now, REFRESH_TOKEN_LIFETIME),
            audience: request.audience().clone(),
            scopes: request.scopes().clone(),
            ..RefreshToken::default()
        };
        let mut state = self.state();
        let arguments = [described, json!(current_refresh_token)];
        state.call("CreateAccessAndRefreshTokens", &arguments)?;
        if !current_refresh_token.is_empty() {
            let old = state.refresh_tokens.remove(current_refresh_token);
            let old = old.ok_or(ERR_NOT_FOUND)?;
            state.access_tokens.remove(&old.access_token);
            if old.expiration < now {
                return Err(ERR_INVALID_TOKEN.into());
            }
            // The scopes of a refreshed token are not narrowed for good.
            refresh.scopes = old.scopes;
        }
        let refresh_id = state.next_id("refresh");
        let expiration = after(now, ACCESS_TOKEN_LIFETIME);
        let access = AccessToken {
            client_id: refresh.client_id.clone(),
            subject: refresh.subject.clone(),
            refresh_token: refresh_id.clone(),
            expiration,
            scopes: request.scopes().clone(),
        };
        refresh.access_token = self.insert_access_token(&mut state, access);
        let access_id = refresh.access_token.clone();
        state.refresh_tokens.insert(refresh_id.clone(), refresh);
        Ok((access_id, refresh_id, expiration))
    }

    async fn token_request_by_refresh_token(&self, refresh_token: &str) -> Result<RefreshToken> {
        let mut state = self.state();
        state.call("TokenRequestByRefreshToken", &[json!(refresh_token)])?;
        let refresh = state.refresh_tokens.get(refresh_token).cloned();
        Ok(refresh.ok_or(ERR_NOT_FOUND)?)
    }

    async fn terminate_session(&self, user_id: &str, client_id: &str) -> Result<()> {
        let mut state = self.state();
        state.call("TerminateSession", &[json!(user_id), json!(client_id)])?;
        let State {
            access_tokens,
            refresh_tokens,
            ..
        } = &mut *state;
        access_tokens.retain(|_, token| {
            let is_kept = token.subject != user_id || token.client_id != client_id;
            if !is_kept {
                refresh_tokens.remove(&token.refresh_token);
            }
            is_kept
        });
        Ok(())
    }

    async fn revoke_token(
        &self,
        token_or_token_id: &str,
        user_id: &str,
        client_id: &str,
    ) -> std::result::Result<(), oidc::Error> {
        let mut state = self.state();
        let arguments = [json!(token_or_token_id), json!(user_id), json!(client_id)];
        if state.call("RevokeToken", &arguments).is_err() {
            return Err(oidc::new_error(ErrorType::ServerError));
        }
        let of_another_client = || {
            Err(oidc::new_error(ErrorType::InvalidClient)
                .with_description("token was not issued for this client"))
        };
        if let Some(token) = state.access_tokens.get(token_or_token_id) {
            if token.client_id != client_id {
                return of_another_client();
            }
            state.access_tokens.remove(token_or_token_id);
            return Ok(());
        }
        let Some(refresh) = state.refresh_tokens.get(token_or_token_id).cloned() else {
            return Ok(());
        };
        if refresh.client_id != client_id {
            return of_another_client();
        }
        state.refresh_tokens.remove(token_or_token_id);
        state.access_tokens.remove(&refresh.access_token);
        Ok(())
    }

    async fn get_refresh_token_info(
        &self,
        client_id: &str,
        token: &str,
    ) -> Result<(String, String)> {
        let mut state = self.state();
        state.call("GetRefreshTokenInfo", &[json!(client_id), json!(token)])?;
        let refresh = state.refresh_tokens.get(token).ok_or(ERR_NOT_FOUND)?;
        if refresh.client_id != client_id {
            return Err(StorageError::InvalidRefreshToken);
        }
        Ok((refresh.subject.clone(), token.to_string()))
    }

    async fn get_client_by_client_id(&self, client_id: &str) -> Result<TestClient> {
        self.state()
            .call("GetClientByClientID", &[json!(client_id)])?;
        self.find_client(client_id)
    }

    async fn authorize_client_id_secret(&self, client_id: &str, client_secret: &str) -> Result<()> {
        let arguments = [json!(client_id), json!(client_secret)];
        self.state().call("AuthorizeClientIDSecret", &arguments)?;
        self.find_client(client_id).map(|_| ())
    }

    async fn client_credentials(&self, client_id: &str, client_secret: &str) -> Result<TestClient> {
        let arguments = [json!(client_id), json!(client_secret)];
        self.state().call("ClientCredentials", &arguments)?;
        self.find_client(client_id)
    }

    async fn client_credentials_token_request(
        &self,
        client_id: &str,
        scopes: Slice<String>,
    ) -> Result<JwtTokenRequest> {
        let arguments = [json!(client_id), go_json(&scopes)];
        self.state()
            .call("ClientCredentialsTokenRequest", &arguments)?;
        self.find_client(client_id)?;
        Ok(JwtTokenRequest {
            subject: client_id.to_string(),
            audience: vec![client_id.to_string()].into(),
            scopes,
        })
    }

    async fn set_userinfo_from_token(
        &self,
        userinfo: &mut UserInfo,
        token_id: &str,
        subject: &str,
        origin: &str,
    ) -> Result<()> {
        let mut state = self.state();
        let arguments = [json!(token_id), json!(subject), json!(origin)];
        state.call("SetUserinfoFromToken", &arguments)?;
        let token = state.access_tokens.get(token_id).ok_or(ERR_NOT_FOUND)?;
        if token.expiration < self.environment.now() {
            return Err(ERR_INVALID_TOKEN.into());
        }
        if token.subject != USER {
            return Err(ERR_NOT_FOUND.into());
        }
        for scope in token.scopes.iter() {
            match scope.as_str() {
                "openid" => userinfo.subject = token.subject.clone(),
                "email" => {
                    userinfo.email = "sysop@ptt.test".to_string();
                    userinfo.email_verified = true;
                }
                "profile" => {
                    userinfo.preferred_username = token.subject.clone();
                    userinfo.name = "Given <Family>".to_string();
                    userinfo.family_name = "<Family>".to_string();
                    userinfo.given_name = "Given".to_string();
                    userinfo.locale = Some(Locale(Tag::parse("zh-Hant-TW")?));
                }
                _ => {}
            }
        }
        Ok(())
    }

    async fn get_key_by_id_and_client_id(
        &self,
        key_id: &str,
        client_id: &str,
    ) -> Result<JsonWebKey> {
        let arguments = [json!(key_id), json!(client_id)];
        self.state().call("GetKeyByIDAndClientID", &arguments)?;
        if client_id != "web" || key_id != self.client_key.key_id {
            return Err(ERR_NOT_FOUND.into());
        }
        Ok(self.client_key.clone())
    }
}
