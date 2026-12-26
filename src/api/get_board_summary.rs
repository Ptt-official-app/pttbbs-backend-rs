use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_NO_BOARD, Failure, OrFail, OrFailWithStatus, UserInfo,
    check_user_read_board, deserialize_user_boards_and_update_db, login_required_path_query,
    to_readable_board_id,
};
use crate::apitypes::{self, FBoardID};
use crate::go_struct;
use crate::pttbbs::api::{LOAD_BOARD_SUMMARY_R, LoadBoardSummaryParams};
use crate::pttbbs::bbs;
use crate::types::now_nano_ts;
use crate::utils::{backend_get, merge_url};

pub const GET_BOARD_SUMMARY_R: &str = "/board/:bid/summary";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetBoardSummaryParams {}

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetBoardSummaryPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
    }
}

/// None when the board disappears after a guest was found to be allowed to read it.
pub type GetBoardSummaryResult = Option<apitypes::BoardSummary>;

pub async fn get_board_summary_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_query(get_board_summary, params, path, request).await
}

pub async fn get_board_summary(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &GetBoardSummaryParams,
    path: &GetBoardSummaryPath,
    c: &Context,
) -> ApiResult<GetBoardSummaryResult> {
    let user_id = &user.user_id;
    let board_id = to_readable_board_id(user, &path.fboard_id).await?;

    // backend get-board-summary
    let params = LoadBoardSummaryParams {};
    let url_map = HashMap::from([("bid", board_id.0.clone())]);
    let url = merge_url(&url_map, LOAD_BOARD_SUMMARY_R);
    let result_b = backend_get(c.request(), &url, &params, BTreeMap::new()).await;
    let result_b: bbs::BoardSummary = result_b.or_fail_with_status()?;

    // update to db
    let the_list_b = [Some(result_b)];
    let boards = deserialize_user_boards_and_update_db(user_id, &the_list_b, now_nano_ts());
    let (board_summaries_db, mut user_board_info_map) = boards.await.or_fail(500)?;

    // check isRead
    check_user_read_board(user_id, &mut user_board_info_map, &board_summaries_db)
        .await
        .or_fail(500)?;

    let user_board_info = user_board_info_map.get(&board_id);
    let user_board_info = user_board_info.ok_or(Failure::new(500, ERR_NO_BOARD))?;
    let board_summary_db = &board_summaries_db[0];
    let summary = apitypes::BoardSummary::new(board_summary_db, "", user_board_info, user_id);
    Ok(Some(summary))
}
