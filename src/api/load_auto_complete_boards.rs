use std::collections::BTreeMap;

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_ASCENDING, DEFAULT_MAX_LIST, ERR_INVALID_LIMIT,
    Failure, LoadGeneralBoardsResult, OrFailWithStatus, UserInfo, is_valid_limit,
    login_required_query, post_load_boards,
};
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::utils::backend_get;

pub const LOAD_AUTO_COMPLETE_BOARDS_R: &str = "/boards/autocomplete";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadAutoCompleteBoardsParams {
        pub keyword: String => Keyword json:"brdname,omitempty" form:"brdname,omitempty" url:"brdname,omitempty";
        pub start_idx: String => StartIdx json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub ascending: bool => Ascending json:"asc,omitzero" form:"asc,omitempty" url:"asc,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }
}

impl LoadAutoCompleteBoardsParams {
    pub fn new() -> Self {
        LoadAutoCompleteBoardsParams {
            ascending: DEFAULT_ASCENDING,
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        }
    }
}

pub async fn load_auto_complete_boards_wrapper(request: ApiRequest) -> Response {
    let params = LoadAutoCompleteBoardsParams::new();
    login_required_query(load_auto_complete_boards, params, request).await
}

pub async fn load_auto_complete_boards(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadAutoCompleteBoardsParams,
    c: &Context,
) -> ApiResult<LoadGeneralBoardsResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    // backend load-auto-complete-boards
    let params_b = pttbbsapi::LoadAutoCompleteBoardsParams {
        start_idx: params.start_idx.clone(),
        keyword: params.keyword.clone(),
        n_boards: params.max,
        asc: params.ascending,
    };
    let url = pttbbsapi::LOAD_AUTO_COMPLETE_BOARDS_R;
    let result_b = backend_get(c.request(), url, &params_b, BTreeMap::new()).await;
    let result_b = result_b.or_fail_with_status()?;

    post_load_boards(&user.user_id, &result_b, url, c).await
}
