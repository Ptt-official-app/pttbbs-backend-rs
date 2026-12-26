use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, ERR_INVALID_TOKEN, Failure, LoginResult,
    UserInfo, form_json, gen_access_and_refresh_tokens, set_token_to_cookie,
};
use crate::go_struct;
use crate::gocompat::Time;
use crate::schema::{delete_oidc_refresh_token, get_oidc_refresh_token};
use crate::types::WEB_CLIENT_ID;

pub const REFRESH_R: &str = "/account/refresh";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct RefreshParams {
        pub client_id: String => ClientID json:"client_id" form:"client_id";
        pub client_secret: String => ClientSecret json:"client_secret" form:"client_secret";

        pub refresh_token: String => RefreshToken json:"refresh_token" form:"refresh_token";
    }
}

pub type RefreshResult = LoginResult;

pub async fn refresh_wrapper(request: ApiRequest) -> Response {
    form_json(refresh, RefreshParams::default(), request).await
}

/// Rotates the refresh token that a login has issued: a new access token and a new refresh token
/// are issued, and the old refresh token (and the access token issued with it) are revoked.
pub async fn refresh(
    _remote_addr: &str,
    _user: &UserInfo,
    params: &RefreshParams,
    c: &Context,
) -> ApiResult<RefreshResult> {
    let refresh_token = &params.refresh_token;
    if refresh_token.is_empty() {
        return Err(Failure::new(400, ERR_INVALID_PARAMS));
    }
    let invalid_token = || Failure::new(401, ERR_INVALID_TOKEN);

    let refresh_token_db = get_oidc_refresh_token(refresh_token).await;
    let refresh_token_db = refresh_token_db.map_err(|_| invalid_token())?;
    let client_id = &refresh_token_db.application_id;
    if !params.client_id.is_empty() && params.client_id != *client_id {
        return Err(invalid_token());
    }
    if refresh_token_db.expiration < Time::now() {
        // It is refused either way.
        let _ = delete_oidc_refresh_token(refresh_token).await;
        return Err(invalid_token());
    }

    let username = &refresh_token_db.subject;
    let tokens = gen_access_and_refresh_tokens(username, client_id, refresh_token).await;
    let tokens = tokens.map_err(|e| {
        tracing::warn!(
            "api.Refresh: unable to genAccessAndRefreshTokens: username: {username} clientID: {client_id} e: {e}"
        );
        invalid_token()
    })?;

    if client_id == WEB_CLIENT_ID {
        set_token_to_cookie(c, &tokens.access_token, &tokens.refresh_token);
    }
    Ok(LoginResult::new(
        username,
        &tokens.access_token,
        &tokens.refresh_token,
        tokens.validity,
        String::new(),
    ))
}
