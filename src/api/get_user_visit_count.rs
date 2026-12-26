use std::collections::BTreeMap;

use axum::response::Response;

use super::{ApiRequest, ApiResult, Context, NoParams, OrFail, UserInfo, query};
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::UUserID;
use crate::schema;
use crate::utils::{NO_PARAMS, backend_get};

pub const GET_USER_VISIT_COUNT_R: &str = "/uservisitcount";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetUserVisitCountResult {
        pub total: i64 => Total json:"total";

        /// Never set, as in Go.
        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn get_user_visit_count_wrapper(request: ApiRequest) -> Response {
    query(get_user_visit_count, NoParams::default(), request).await
}

pub async fn get_user_visit_count(
    _remote_addr: &str,
    _user: &UserInfo,
    _params: &NoParams,
    c: &Context,
) -> ApiResult<GetUserVisitCountResult> {
    let url = pttbbsapi::GET_USER_VISIT_COUNT_R;
    let (_, result_b) = backend_get(c.request(), url, &NO_PARAMS, BTreeMap::new()).await;
    let result_b: pttbbsapi::GetUserVisitCountResult = result_b.or_fail(500)?;

    let current_user_visit_count = schema::get_user_visit_count().await;
    Ok(GetUserVisitCountResult {
        total: i64::from(result_b.total).wrapping_add(current_user_visit_count),
        ..Default::default()
    })
}
