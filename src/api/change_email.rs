use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_CLIENT, ERR_INVALID_PARAMS, ERR_INVALID_USER,
    Failure, OrFail, OrFailWithStatus, UserInfo, check_client, get_client_info,
    get_email_token_info, login_required_path_json,
};
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::UUserID;
use crate::schema::{create_user_email, update_user_email_is_default};
use crate::types::now_nano_ts;
use crate::utils::{backend_post, merge_url};

pub const CHANGE_EMAIL_R: &str = "/user/:user_id/changeemail";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangeEmailParams {
        pub client_id: String => ClientID json:"client_id" form:"client_id";
        pub client_secret: String => ClientSecret json:"client_secret" form:"client_secret";
        pub jwt: String => Jwt json:"token" form:"token" url:"token";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangeEmailPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangeEmailResult {
        pub email: String => Email json:"email";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn change_email_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(change_email, params, path, request).await
}

pub async fn change_email(
    _remote_addr: &str,
    user: &UserInfo,
    params: &ChangeEmailParams,
    path: &ChangeEmailPath,
    c: &Context,
) -> ApiResult<ChangeEmailResult> {
    let client = check_client(&params.client_id, &params.client_secret).await;
    let client = client.ok_or(Failure::new(400, ERR_INVALID_PARAMS))?;

    let token =
        get_email_token_info(&params.jwt, pttbbsapi::CONTEXT_CHANGE_EMAIL.into(), c).await?;
    if get_client_info(&client) != token.client_info {
        return Err(Failure::new(403, ERR_INVALID_CLIENT));
    }
    if path.user_id != token.user_id {
        return Err(Failure::new(403, ERR_INVALID_USER));
    }

    // create db-record first to avoid race-condition
    let created = create_user_email(&token.user_id, &token.email, false, now_nano_ts());
    created.await.or_fail(403)?;

    let params_b = pttbbsapi::ChangeEmailParams {
        jwt: params.jwt.clone(),
    };
    let url_map = HashMap::from([("uid", path.user_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::CHANGE_EMAIL_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::ChangeEmailResult = result_b.or_fail_with_status()?;

    // update db-record to complete the record.
    update_user_email_is_default(&token.user_id, &result_b.email, true, now_nano_ts())
        .await
        .or_fail(200)?;

    Ok(ChangeEmailResult {
        email: result_b.email,
        token_user: user.user_id.clone(),
    })
}
