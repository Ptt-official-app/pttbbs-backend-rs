use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, Failure, OrFail, OrFailWithStatus,
    USER_SET_ID_EMAIL_HTML_R, UserInfo, check_client, check_unique_id_email, get_client_info,
    login_required_path_json, serialize_email_token_and_email,
};
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::UUserID;
use crate::types::{IDEMAILTOKEN_TEMPLATE_CONTENT, IDEMAILTOKEN_TITLE};
use crate::utils::{backend_post, merge_url};

pub const ATTEMPT_SET_ID_EMAIL_R: &str = "/user/:user_id/attemptsetidemail";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptSetIDEmailParams {
        pub client_id: String => ClientID json:"client_id" form:"client_id";
        pub client_secret: String => ClientSecret json:"client_secret" form:"client_secret";

        pub password: String => Password json:"password" form:"password";
        pub email: String => Email json:"email";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptSetIDEmailPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptSetIDEmailResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub email: String => Email json:"email";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn attempt_set_id_email_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(attempt_set_id_email, params, path, request).await
}

/// go-pttbbs checks the password, and that the user of the token may change the user of the path.
pub async fn attempt_set_id_email(
    _remote_addr: &str,
    user: &UserInfo,
    params: &AttemptSetIDEmailParams,
    path: &AttemptSetIDEmailPath,
    c: &Context,
) -> ApiResult<AttemptSetIDEmailResult> {
    check_unique_id_email(&params.email).await.or_fail(403)?;
    let client = check_client(&params.client_id, &params.client_secret).await;
    let client = client.ok_or(Failure::new(400, ERR_INVALID_PARAMS))?;

    let params_b = pttbbsapi::AttemptSetIDEmailParams {
        client_info: get_client_info(&client),
        passwd: params.password.clone(),
        email: params.email.clone(),
    };
    let url_map = HashMap::from([("uid", path.user_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::ATTEMPT_SET_ID_EMAIL_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::AttemptSetIDEmailResult = result_b.or_fail_with_status()?;

    serialize_email_token_and_email(
        &params.email,
        &IDEMAILTOKEN_TITLE.get(),
        &result_b.user_id,
        &result_b.jwt,
        USER_SET_ID_EMAIL_HTML_R,
        &IDEMAILTOKEN_TEMPLATE_CONTENT.get(),
    )
    .await
    .or_fail(500)?;

    Ok(AttemptSetIDEmailResult {
        user_id: path.user_id.clone(),
        email: params.email.clone(),
        token_user: user.user_id.clone(),
    })
}
