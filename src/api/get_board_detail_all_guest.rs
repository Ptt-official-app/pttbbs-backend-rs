use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, GetBoardDetailParams, GetBoardDetailPath, GetBoardDetailResult,
    UserInfo, get_board_detail, path_query,
};

pub async fn get_board_detail_all_guest_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    path_query(get_board_detail_all_guest, params, path, request).await
}

pub async fn get_board_detail_all_guest(
    remote_addr: &str,
    user: &UserInfo,
    params: &GetBoardDetailParams,
    path: &GetBoardDetailPath,
    c: &Context,
) -> ApiResult<GetBoardDetailResult> {
    let user = UserInfo::guest(user.is_over18);
    get_board_detail(remote_addr, &user, params, path, c).await
}
