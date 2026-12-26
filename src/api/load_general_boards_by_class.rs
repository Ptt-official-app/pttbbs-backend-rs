use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, LoadGeneralBoardsParams, LoadGeneralBoardsResult, UserInfo,
    load_general_boards_core, login_required_query,
};
use crate::pttbbs::api as pttbbsapi;

pub const LOAD_GENERAL_BOARDS_BY_CLASS_R: &str = "/boards/byclass";

pub async fn load_general_boards_by_class_wrapper(request: ApiRequest) -> Response {
    let params = LoadGeneralBoardsParams::new();
    login_required_query(load_general_boards_by_class, params, request).await
}

pub async fn load_general_boards_by_class(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadGeneralBoardsParams,
    c: &Context,
) -> ApiResult<LoadGeneralBoardsResult> {
    load_general_boards_core(user, params, c, pttbbsapi::LOAD_GENERAL_BOARDS_BY_CLASS_R).await
}
