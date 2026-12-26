use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, GetBoardSummaryParams, GetBoardSummaryPath,
    GetBoardSummaryResult, OrFail, UserInfo, path_query, to_readable_board_id,
};
use crate::apitypes::{self, UserBoardInfo};
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::NBRD_BOARD;
use crate::schema;

pub async fn get_board_summary_all_guest_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    path_query(get_board_summary_all_guest, params, path, request).await
}

pub async fn get_board_summary_all_guest(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &GetBoardSummaryParams,
    path: &GetBoardSummaryPath,
    _c: &Context,
) -> ApiResult<GetBoardSummaryResult> {
    let user = UserInfo::guest(user.is_over18);
    let board_id = to_readable_board_id(&user, &path.fboard_id).await?;

    let board_summary_db = schema::get_board_summary(&board_id).await.or_fail(500)?;
    Ok(to_result(board_summary_db, &user.user_id))
}

pub(super) fn to_result(
    board_summary_db: Option<schema::BoardSummary>,
    user_id: &UUserID,
) -> GetBoardSummaryResult {
    let board_summary_db = board_summary_db?;
    let user_board_info = UserBoardInfo {
        stat: NBRD_BOARD,
        ..Default::default()
    };
    Some(apitypes::BoardSummary::new(
        &board_summary_db,
        "",
        &user_board_info,
        user_id,
    ))
}
