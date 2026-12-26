//! The calls that `tools/oidcop/calls_test.go` answers in the Go version, with the same results.

use serde_json::{Value, json};

use super::op::Storage as _;
use super::op::storage::{self, StorageError, TokenRequest};
use super::server::Provider;
use super::{Storage, auth_callback_url};
use crate::gocompat::json::{from_slice, to_vec};
use crate::gocompat::{GoValue, Slice, Time};
use crate::oidc::language::Tag;
use crate::oidc::oidc::claims::{Locales, SpaceDelimitedArray};
use crate::oidc::oidc::introspection::IntrospectionResponse;
use crate::oidc::oidc::userinfo::UserInfo;
use crate::oidc::oidc::{AuthRequest, ResponseMode, ResponseType};
use crate::oidc::op::ACCESS_TOKEN_TYPE_JWT;
use crate::schema::{self, OIDCAuthRequest};

/// `rustText`
fn text(value: &dyn GoValue) -> String {
    String::from_utf8(to_vec(value).unwrap()).unwrap()
}

fn value(value: &dyn GoValue) -> Value {
    serde_json::from_str(&text(value)).unwrap()
}

/// What the Go version answers with: the result, or the error and what kind it is.
pub fn answer(result: storage::Result<Value>) -> Value {
    match result {
        Ok(result) => json!({ "result": result }),
        Err(error) => {
            let kind = match &error {
                StorageError::Oidc(_) => "oidc",
                StorageError::InvalidRefreshToken => "refresh",
                StorageError::Other(_) => "other",
            };
            json!({ "error": error.to_string(), "kind": kind })
        }
    }
}

async fn auth_request<R: storage::AuthRequest + GoValue>(
    result: storage::Result<R>,
) -> storage::Result<Value> {
    let mut request = result?;
    // The order matters: the methods load the login into the request.
    let stored = text(&request);
    let auth_time = value(&request.auth_time().await);
    let subject = request.subject().await;
    let done = request.done().await;
    Ok(json!({
        "stored": stored, "auth_time": auth_time, "subject": subject, "done": done,
        "id": request.id(), "acr": request.acr(), "amr": value(request.amr()),
        "audience": value(request.audience()), "client_id": request.client_id(),
        "code_challenge": value(&request.code_challenge().cloned()), "nonce": request.nonce(),
        "redirect_uri": request.redirect_uri(), "response_type": request.response_type().0,
        "response_mode": request.response_mode().0, "scopes": value(request.scopes()),
        "state": request.state(),
    }))
}

fn client<C: storage::Client>(result: storage::Result<C>) -> storage::Result<Value> {
    let client = result?;
    let response_types: Vec<_> = client.response_types().iter().map(|t| &t.0).collect();
    let grant_types: Vec<_> = client.grant_types().iter().map(|t| &t.0).collect();
    Ok(json!({
        "id": client.id(), "application_type": client.application_type().0,
        "access_token_type": client.access_token_type().0, "redirect_uris": client.redirect_uris(),
        "post_logout_redirect_uris": client.post_logout_redirect_uris(),
        "response_types": response_types, "grant_types": grant_types,
        "login_url": client.login_url("request 1"),
        "id_token_lifetime": client.id_token_lifetime().0,
    }))
}

fn refresh_request<R: storage::RefreshTokenRequest>(mut request: R) -> Value {
    let mut result = json!({
        "amr": value(request.amr()), "audience": value(request.audience()),
        "auth_time": value(&request.auth_time()), "client_id": request.client_id(),
        "scopes": value(request.scopes()), "subject": request.subject(),
    });
    request.set_current_scopes(vec!["changed".to_string()].into());
    result["changed_scopes"] = value(request.scopes());
    result
}

fn tokens((id, refresh_token, expiration): (String, String, Time)) -> Value {
    json!({ "id": id, "refresh_token": refresh_token, "expiration": value(&expiration) })
}

/// Go decodes the parameters from JSON, which no request does.
fn parse_auth_request(text: &str) -> AuthRequest {
    let fields: Value = serde_json::from_str(text).unwrap();
    let field = |name: &str| fields[name].as_str().unwrap_or_default().to_string();
    let list = |name: &str| {
        let mut list = SpaceDelimitedArray::default();
        if let Some(value) = fields.get(name) {
            from_slice(value.to_string().as_bytes(), &mut list).unwrap();
        }
        list.0
    };
    let mut ui_locales = Locales::default();
    if let Some(value) = fields.get("ui_locales") {
        from_slice(value.to_string().as_bytes(), &mut ui_locales).unwrap();
    }
    let ui_locales: Slice<Tag> = ui_locales.0;
    AuthRequest {
        scopes: list("scope"),
        response_type: ResponseType(field("response_type")),
        client_id: field("client_id"),
        redirect_uri: field("redirect_uri"),
        state: field("state"),
        nonce: field("nonce"),
        response_mode: ResponseMode(field("response_mode")),
        prompt: list("prompt"),
        max_age: fields["max_age"]
            .as_u64()
            .map(|age| usize::try_from(age).unwrap()),
        ui_locales,
        login_hint: field("login_hint"),
        code_challenge: field("code_challenge"),
        code_challenge_method: field("code_challenge_method").as_str().into(),
        ..Default::default()
    }
}

/// `CreateAccessToken`, or `CreateAccessAndRefreshTokens` with the current refresh token.
async fn create_tokens(
    s: &Storage,
    kind: &str,
    name: &str,
    current: Option<&str>,
) -> storage::Result<Value> {
    let scopes: Slice<String> = vec!["a".to_string(), "b".to_string()].into();
    let mut auth_request = OIDCAuthRequest::new_by_username(name, "app");
    let mut refresh_request;
    let jwt_request;
    let request = match kind {
        "id" => {
            auth_request = s.auth_request_by_id(name).await.unwrap();
            TokenRequest::Auth(&mut auth_request)
        }
        "username" => TokenRequest::Auth(&mut auth_request),
        "refresh" => {
            refresh_request = s.token_request_by_refresh_token(name).await.unwrap();
            TokenRequest::Refresh(&mut refresh_request)
        }
        "client" => {
            let request = s.client_credentials_token_request(name, scopes).await;
            jwt_request = request.unwrap();
            TokenRequest::Jwt(&jwt_request)
        }
        other => panic!("{other}"),
    };
    match current {
        None => {
            let (id, expiration) = s.create_access_token(request).await?;
            Ok(json!({ "id": id, "expiration": value(&expiration) }))
        }
        Some(current) => {
            let created = s.create_access_and_refresh_tokens(request, current).await?;
            Ok(tokens(created))
        }
    }
}

/// `callRust`
pub async fn call(provider: &Provider, function: &str, a: &[String]) -> Value {
    let s = provider.storage();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let done = |result: storage::Result<()>| result.map(|()| Value::Null);
    answer(match function {
        "SetAuthRequestIsAuth" => {
            let secret = schema::set_auth_request_is_auth(a[0], a[1]).await;
            secret.map(Value::from).map_err(StorageError::from)
        }
        "AUTH_CALLBACK_URL" => Ok(auth_callback_url(a[0], a[1]).into()),
        "CreateAuthRequest" => {
            let request = parse_auth_request(a[0]);
            auth_request(s.create_auth_request(&request, a[1]).await).await
        }
        "AuthRequestByID" => auth_request(s.auth_request_by_id(a[0]).await).await,
        "AuthRequestByCode" => auth_request(s.auth_request_by_code(a[0]).await).await,
        "SaveAuthCode" => done(s.save_auth_code(a[0], a[1]).await),
        "DeleteAuthRequest" => done(s.delete_auth_request(a[0]).await),
        "CreateAccessToken" => create_tokens(s, a[0], a[1], None).await,
        "CreateAccessAndRefreshTokens" => create_tokens(s, a[0], a[1], Some(a[2])).await,
        "TokenRequestByRefreshToken" => {
            let request = s.token_request_by_refresh_token(a[0]).await;
            request.map(refresh_request)
        }
        "TerminateSession" => done(s.terminate_session(a[0], a[1]).await),
        "RevokeToken" => {
            let revoked = s.revoke_token(a[0], a[1], a[2]).await;
            done(revoked.map_err(StorageError::from))
        }
        "GetRefreshTokenInfo" => {
            let info = s.get_refresh_token_info(a[0], a[1]).await;
            info.map(|(user_id, token_id)| json!([user_id, token_id]))
        }
        "GetClientByClientID" => client(s.get_client_by_client_id(a[0]).await),
        "ClientCredentials" => client(s.client_credentials(a[0], a[1]).await),
        "AuthorizeClientIDSecret" => done(s.authorize_client_id_secret(a[0], a[1]).await),
        "ClientCredentialsTokenRequest" => {
            let scopes = vec!["a".to_string(), "b".to_string()].into();
            let request = s.client_credentials_token_request(a[0], scopes).await;
            request.map(|request| {
                json!({
                    "subject": request.subject, "audience": value(&request.audience),
                    "scopes": value(&request.scopes),
                })
            })
        }
        "SetUserinfoFromToken" => {
            let mut userinfo = UserInfo::default();
            let result = s
                .set_userinfo_from_token(&mut userinfo, a[0], a[1], a[2])
                .await;
            let mut answer = answer(done(result));
            answer["result"] = text(&userinfo).into();
            return answer;
        }
        "SetIntrospectionFromToken" => {
            let mut introspection = IntrospectionResponse::default();
            let result = s
                .set_introspection_from_token(&mut introspection, a[0], a[1], a[2])
                .await;
            let mut answer = answer(done(result));
            answer["result"] = text(&introspection).into();
            return answer;
        }
        "GetKeyByIDAndClientID" => {
            let key = s.get_key_by_id_and_client_id(a[0], a[1]).await;
            key.map(|key| {
                let hex: String = key.key.iter().map(|b| format!("{b:02x}")).collect();
                json!([key.key_id, hex])
            })
        }
        "GenAccessAndRefreshTokens" => gen_tokens(provider, a[0], a[1], a[2]).await,
        "VerifyAccessToken" => {
            let claims = provider.verify_access_token(a[0]);
            Ok(claims.map_or(Value::Null, |claims| value(&claims)))
        }
        other => panic!("unknown function {other}"),
    })
}

/// `api.genAccessAndRefreshTokens`
async fn gen_tokens(
    provider: &Provider,
    username: &str,
    client_id: &str,
    refresh_token: &str,
) -> storage::Result<Value> {
    let client = schema::get_client(client_id).await?;
    let mut request = OIDCAuthRequest::new_by_username(username, client_id);
    let request = TokenRequest::Auth(&mut request);
    let created = provider
        .create_access_token(request, ACCESS_TOKEN_TYPE_JWT, &client, refresh_token)
        .await?;
    // It is a bit less than the lifetime.
    let seconds = (created.validity.0 as f64 / 10e9).round() * 10.0;
    Ok(json!({
        "access_token": created.access_token, "refresh_token": created.refresh_token,
        "seconds": seconds as i64,
    }))
}
