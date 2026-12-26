use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, OrFail, UserInfo, form_json,
    gen_email_verification_token_and_send_email,
};
use crate::go_struct;
use crate::types::{
    ATTEMPT_REGISTER_USER_TEMPLATE_CONTENT, ATTEMPT_REGISTER_USER_TITLE, REGISTER_USER_URL,
};

pub const ATTEMPT_REGISTER_USER_R: &str = "/account/attemptregister";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptRegisterUserParams {
        pub email: String => Email json:"email" form:"email";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptRegisterUserResult {}
}

pub async fn attempt_register_user_wrapper(request: ApiRequest) -> Response {
    let params = AttemptRegisterUserParams::default();
    form_json(attempt_register_user, params, request).await
}

pub async fn attempt_register_user(
    _remote_addr: &str,
    _user: &UserInfo,
    params: &AttemptRegisterUserParams,
    _c: &Context,
) -> ApiResult<AttemptRegisterUserResult> {
    gen_email_verification_token_and_send_email(
        &params.email,
        &ATTEMPT_REGISTER_USER_TITLE.get(),
        &REGISTER_USER_URL.get(),
        &ATTEMPT_REGISTER_USER_TEMPLATE_CONTENT.get(),
    )
    .await
    .or_fail(500)?;
    Ok(AttemptRegisterUserResult::default())
}
