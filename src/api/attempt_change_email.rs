use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, Failure, OrFail, OrFailWithStatus,
    USER_CHANGE_EMAIL_HTML_R, UserInfo, check_client, check_unique_email, get_client_info,
    login_required_path_json, serialize_email_token_and_email,
};
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::UUserID;
use crate::types::{EMAILTOKEN_TEMPLATE_CONTENT, EMAILTOKEN_TITLE};
use crate::utils::{backend_post, merge_url};

pub const ATTEMPT_CHANGE_EMAIL_R: &str = "/user/:user_id/attemptchangeemail";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptChangeEmailParams {
        pub client_id: String => ClientID json:"client_id" form:"client_id";
        pub client_secret: String => ClientSecret json:"client_secret" form:"client_secret";

        pub password: String => Password json:"password" form:"password";
        pub email: String => Email json:"email" form:"email";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptChangeEmailPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptChangeEmailResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub email: String => Email json:"email";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn attempt_change_email_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(attempt_change_email, params, path, request).await
}

/// go-pttbbs checks the password, and that the user of the token may change the user of the path.
pub async fn attempt_change_email(
    _remote_addr: &str,
    user: &UserInfo,
    params: &AttemptChangeEmailParams,
    path: &AttemptChangeEmailPath,
    c: &Context,
) -> ApiResult<AttemptChangeEmailResult> {
    check_unique_email(&params.email).await.or_fail(403)?;
    let client = check_client(&params.client_id, &params.client_secret).await;
    let client = client.ok_or(Failure::new(400, ERR_INVALID_PARAMS))?;

    let params_b = pttbbsapi::AttemptChangeEmailParams {
        client_info: get_client_info(&client),
        passwd: params.password.clone(),
        email: params.email.clone(),
    };
    let url_map = HashMap::from([("uid", path.user_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::ATTEMPT_CHANGE_EMAIL_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::AttemptChangeEmailResult = result_b.or_fail_with_status()?;

    serialize_email_token_and_email(
        &params.email,
        &EMAILTOKEN_TITLE.get(),
        &result_b.user_id,
        &result_b.jwt,
        USER_CHANGE_EMAIL_HTML_R,
        &EMAILTOKEN_TEMPLATE_CONTENT.get(),
    )
    .await
    .or_fail(500)?;

    Ok(AttemptChangeEmailResult {
        user_id: path.user_id.clone(),
        email: params.email.clone(),
        token_user: user.user_id.clone(),
    })
}
