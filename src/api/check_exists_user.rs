use std::collections::BTreeMap;

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, Failure, OrFailWithStatus, UserInfo,
    check_client, form_json,
};
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::utils::backend_post;

pub const CHECK_EXISTS_USER_R: &str = "/account/existsuser";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CheckExistsUserParams {
        pub client_id: String => ClientID json:"client_id" form:"client_id";
        pub client_secret: String => ClientSecret json:"client_secret" form:"client_secret";

        pub username: String => Username json:"username" form:"username";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CheckExistsUserResult {
        pub is_exists: bool => IsExists json:"is_exists";
    }
}

pub async fn check_exists_user_wrapper(request: ApiRequest) -> Response {
    form_json(check_exists_user, CheckExistsUserParams::default(), request).await
}

pub async fn check_exists_user(
    _remote_addr: &str,
    _user: &UserInfo,
    params: &CheckExistsUserParams,
    c: &Context,
) -> ApiResult<CheckExistsUserResult> {
    let client = check_client(&params.client_id, &params.client_secret).await;
    client.ok_or(Failure::new(400, ERR_INVALID_PARAMS))?;

    let params_b = pttbbsapi::CheckExistsUserParams {
        username: params.username.clone(),
    };
    let url = pttbbsapi::CHECK_EXISTS_USER_R;
    let result_b = backend_post(c.request(), url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::CheckExistsUserResult = result_b.or_fail_with_status()?;
    Ok(CheckExistsUserResult {
        is_exists: result_b.is_exists,
    })
}
