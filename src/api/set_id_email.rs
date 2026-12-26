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
use crate::schema::{create_user_id_email, update_user_id_email_is_set};
use crate::types::now_nano_ts;
use crate::utils::{backend_post, merge_url};

pub const SET_ID_EMAIL_R: &str = "/user/:user_id/setidemail";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct SetIDEmailParams {
        pub client_id: String => ClientID json:"client_id" form:"client_id";
        pub client_secret: String => ClientSecret json:"client_secret" form:"client_secret";
        pub jwt: String => Jwt json:"token" form:"token" url:"token";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct SetIDEmailPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct SetIDEmailResult {
        pub email: String => Email json:"idemail";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn set_id_email_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(set_id_email, params, path, request).await
}

pub async fn set_id_email(
    _remote_addr: &str,
    user: &UserInfo,
    params: &SetIDEmailParams,
    path: &SetIDEmailPath,
    c: &Context,
) -> ApiResult<SetIDEmailResult> {
    let client = check_client(&params.client_id, &params.client_secret).await;
    let client = client.ok_or(Failure::new(400, ERR_INVALID_PARAMS))?;

    let token =
        get_email_token_info(&params.jwt, pttbbsapi::CONTEXT_SET_ID_EMAIL.into(), c).await?;
    if get_client_info(&client) != token.client_info {
        return Err(Failure::new(403, ERR_INVALID_CLIENT));
    }
    if path.user_id != token.user_id {
        return Err(Failure::new(403, ERR_INVALID_USER));
    }

    // create db-record first to avoid race-condition
    let created = create_user_id_email(&token.user_id, &token.email, now_nano_ts());
    created.await.or_fail(403)?;

    let params_b = pttbbsapi::SetIDEmailParams {
        jwt: params.jwt.clone(),
        is_set: true,
    };
    let url_map = HashMap::from([("uid", path.user_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::SET_ID_EMAIL_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::SetIDEmailResult = result_b.or_fail_with_status()?;

    // update db-record to complete the record.
    update_user_id_email_is_set(&token.user_id, &result_b.email, true, now_nano_ts())
        .await
        .or_fail(200)?;

    Ok(SetIDEmailResult {
        email: result_b.email,
        token_user: user.user_id.clone(),
    })
}
