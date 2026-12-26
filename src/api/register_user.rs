use axum::response::Response;

use super::{
    ApiRequest, Context, Redirect, RedirectResult, UserInfo, gen_access_and_refresh_tokens,
    gen_user_id, gen_username, get_email_from_email_verification_token, redirect_query,
    set_token_to_cookie,
};
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::types::{FRONTEND_ERR_URL, FRONTEND_INIT_URL, WEB_CLIENT_ID};

pub const REGISTER_USER_R: &str = "/account/register";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct RegisterUserParams {
        pub token: String => Token json:"token" form:"token" url:"token";
    }
}

pub async fn register_user_wrapper(request: ApiRequest) -> Response {
    redirect_query(register_user, RegisterUserParams::default(), request).await
}

pub async fn register_user(
    _remote_addr: &str,
    _user: &UserInfo,
    params: &RegisterUserParams,
    c: &Context,
) -> RedirectResult {
    Ok(match create_user_and_log_in(&params.token, c).await {
        Ok(()) => Redirect::to(FRONTEND_INIT_URL.get()),
        Err(e) => Redirect {
            path: FRONTEND_ERR_URL.get(),
            error: Some(e),
        },
    })
}

async fn create_user_and_log_in(token: &str, c: &Context) -> Result<()> {
    let email = get_email_from_email_verification_token(token).await?;

    // create db-record first to avoid race-condition
    let user_id = gen_user_id(&email).await?;
    let username = gen_username(&user_id).await?;

    let tokens = gen_access_and_refresh_tokens(&username, WEB_CLIENT_ID, "").await?;
    set_token_to_cookie(c, &tokens.access_token, &tokens.refresh_token);
    Ok(())
}
