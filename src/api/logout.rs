use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, NoParams, UserInfo, form_logout, nil_pointer_error,
    parse_access_token, remove_token_from_cookie, revoke_access_token, revoke_refresh_token,
};
use crate::schema::{UserVisit, get_user_username_over18_by_username, update_user_visit};
use crate::types::{REFRESH_TOKEN_NAME, now_nano_ts};

pub const LOGOUT_R: &str = "/account/logout";

pub async fn logout_wrapper(request: ApiRequest) -> Response {
    form_logout(logout, NoParams::default(), request).await
}

/// Revokes the access token (and its refresh token) in the token store, and removes the tokens from
/// the cookies.
///
/// The access token is a JWT. Without revoking it in the token store it would still be valid until
/// it expires.
pub async fn logout(
    _remote_addr: &str,
    _user: &UserInfo,
    _params: &NoParams,
    c: &Context,
) -> ApiResult<()> {
    let token = c.access_token();
    if !token.is_empty() {
        match parse_access_token(&token).await {
            Ok(claims) => revoke_and_count_visit(&claims.jwt_id, &claims.subject, c).await,
            // Go only recovers from this panic where it verifies the token of a login.
            Err(e) if e == nil_pointer_error() => panic!("{e}"),
            Err(_) => {}
        }
    }

    let refresh_token = c.cookie(&REFRESH_TOKEN_NAME.get());
    if !refresh_token.is_empty()
        && let Err(e) = revoke_refresh_token(&refresh_token).await
    {
        tracing::warn!("api.Logout: unable to revokeRefreshToken: e: {e}");
    }

    remove_token_from_cookie(c);
    Ok(())
}

async fn revoke_and_count_visit(token_id: &str, username: &str, c: &Context) {
    if let Err(e) = revoke_access_token(token_id).await {
        tracing::warn!("api.Logout: unable to revokeAccessToken: tokenID: {token_id} e: {e}");
    }

    if let Ok(Some(user)) = get_user_username_over18_by_username(username).await {
        let user_visit = UserVisit {
            user_id: user.user_id,
            action: format!("{}:{}", c.method(), c.path()),
            update_nano_ts: now_nano_ts(),
        };
        // Only counts the visitors, so a failure must not fail the logout.
        let _ = update_user_visit(&user_visit).await;
    }
}
