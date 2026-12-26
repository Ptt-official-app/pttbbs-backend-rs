use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, LoadPopularBoardsResult, NoParams, OrFail, UserInfo, guest_id,
    query,
};
use crate::apitypes::UserBoardInfo;
use crate::pttbbs::ptttype::NBRD_BOARD;
use crate::schema;

pub async fn load_popular_boards_all_guest_wrapper(request: ApiRequest) -> Response {
    query(load_popular_boards_all_guest, NoParams {}, request).await
}

pub async fn load_popular_boards_all_guest(
    _remote_addr: &str,
    _user: &UserInfo,
    _params: &NoParams,
    _c: &Context,
) -> ApiResult<LoadPopularBoardsResult> {
    let board_summaries_db = schema::get_popular_board_summaries().await.or_fail(500)?;

    let user_board_info = UserBoardInfo {
        stat: NBRD_BOARD,
        ..Default::default()
    };
    let user_board_info_map = board_summaries_db
        .iter()
        .map(|board| (board.bboard_id.clone(), user_board_info.clone()))
        .collect();

    Ok(LoadPopularBoardsResult::new(
        &board_summaries_db,
        &user_board_info_map,
        &guest_id(),
    ))
}
