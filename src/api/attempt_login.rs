use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, UserInfo, form_json, gen_2fa_token_and_send_email,
    login_input_to_username_email,
};
use crate::go_struct;
use crate::types::{
    ATTEMPT_LOGIN_TEMPLATE_CONTENT, ATTEMPT_LOGIN_TITLE, EXPIRE_ATTEMPT_LOGIN_EMAIL_TS_DURATION,
};

pub const ATTEMPT_LOGIN_R: &str = "/account/attemptlogin";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptLoginParams {
        pub input: String => Input json:"input" form:"input";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptLoginResult {}
}

pub async fn attempt_login_wrapper(request: ApiRequest) -> Response {
    form_json(attempt_login, AttemptLoginParams::default(), request).await
}

/// Always succeeds, so the response does not reveal whether the account exists.
pub async fn attempt_login(
    _remote_addr: &str,
    _user: &UserInfo,
    params: &AttemptLoginParams,
    _c: &Context,
) -> ApiResult<AttemptLoginResult> {
    let input = &params.input;
    let (user_id, username, email) = match login_input_to_username_email(input).await {
        Ok(found) => found,
        Err(e) => {
            tracing::error!(
                "api.AttemptLogin: unable to get loginInputToUsernameEmail: input: {input} e: {e}"
            );
            return Ok(AttemptLoginResult::default());
        }
    };

    let title = ATTEMPT_LOGIN_TITLE.get();
    let content = ATTEMPT_LOGIN_TEMPLATE_CONTENT.get();
    let sent = gen_2fa_token_and_send_email(
        &user_id,
        &username,
        &email,
        &title,
        &content,
        EXPIRE_ATTEMPT_LOGIN_EMAIL_TS_DURATION.get(),
    );
    if let Err(e) = sent.await {
        tracing::error!(
            "api.AttemptLogin: unable to gen2FATokenAndSendEmail: input: {input} userID: {user_id} email: {email} e: {e}"
        );
    }
    Ok(AttemptLoginResult::default())
}
