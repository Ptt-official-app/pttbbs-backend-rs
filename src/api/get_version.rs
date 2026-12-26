use std::collections::BTreeMap;

use axum::response::Response;

use super::{ApiRequest, ApiResult, Context, NoParams, OrFailWithStatus, UserInfo, query};
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::types::{GIT_VERSION, VERSION};
use crate::utils::{NO_PARAMS, backend_get};

pub const GET_VERSION_R: &str = "/version";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetVersionResult {
        pub version: String => Version json:"version";
        pub git_version: String => GitVersion json:"commit";

        pub ptt_version: String => PttVersion json:"pttversion";
        pub ptt_git_version: String => PttGitVersion json:"pttcommit";
    }
}

pub async fn get_version_wrapper(request: ApiRequest) -> Response {
    query(get_version, NoParams {}, request).await
}

pub async fn get_version(
    _remote_addr: &str,
    _user: &UserInfo,
    _params: &NoParams,
    c: &Context,
) -> ApiResult<GetVersionResult> {
    let url = pttbbsapi::GET_VERSION_R;
    let result_b = backend_get(c.request(), url, &NO_PARAMS, BTreeMap::new()).await;
    let result_b: pttbbsapi::GetVersionResult = result_b.or_fail_with_status()?;

    Ok(GetVersionResult {
        version: VERSION.get(),
        git_version: GIT_VERSION.get(),
        ptt_version: result_b.version,
        ptt_git_version: result_b.git_version,
    })
}
