use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, Failure, LoginResult, OrFailWithStatus,
    UserInfo, check_client, get_client_info, login_required_path_json,
};
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::UUserID;
use crate::utils::{backend_post, merge_url};

pub const CHANGE_PASSWD_R: &str = "/user/:user_id/updatepasswd";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangePasswdParams {
        pub client_id: String => ClientID json:"client_id" form:"client_id";
        pub client_secret: String => ClientSecret json:"client_secret" form:"client_secret";

        pub orig_password: String => OrigPassword json:"orig_password" form:"orig_password";
        pub password: String => Password json:"password" form:"password";
        pub password_confirm: String => PasswordConfirm
            json:"password_confirm" form:"password_confirm";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangePasswdPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }
}

pub type ChangePasswdResult = LoginResult;

pub async fn change_passwd_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(change_passwd, params, path, request).await
}

/// go-pttbbs checks the original password, and that the user of the token may change the user of the
/// path.
pub async fn change_passwd(
    _remote_addr: &str,
    _user: &UserInfo,
    params: &ChangePasswdParams,
    path: &ChangePasswdPath,
    c: &Context,
) -> ApiResult<ChangePasswdResult> {
    if params.password != params.password_confirm {
        return Err(Failure::new(400, ERR_INVALID_PARAMS));
    }
    let client = check_client(&params.client_id, &params.client_secret).await;
    let client = client.ok_or(Failure::new(400, ERR_INVALID_PARAMS))?;

    let params_b = pttbbsapi::ChangePasswdParams {
        client_info: get_client_info(&client),
        orig_passwd: params.orig_password.clone(),
        passwd: params.password.clone(),
    };
    let url_map = HashMap::from([("uid", path.user_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::CHANGE_PASSWD_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::ChangePasswdResult = result_b.or_fail_with_status()?;
    Ok(result_b.into())
}

impl From<pttbbsapi::ChangePasswdResult> for ChangePasswdResult {
    fn from(result_b: pttbbsapi::ChangePasswdResult) -> Self {
        ChangePasswdResult {
            username: result_b.user_id.0,
            access_token: result_b.jwt,
            token_type: "bearer".to_string(),
            refresh_token: result_b.refresh,
            access_expire_ts: result_b.access_expire.0 as u64,
            refresh_expire_ts: result_b.refresh_expire.0 as u64,
            redirect_uri: String::new(),
        }
    }
}
