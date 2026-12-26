use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, NoParams, OrFail, UserBoardInfoMap, UserInfo,
    check_user_fav_board, check_user_read_board, deserialize_user_pb_boards_and_update_db,
    login_required_query,
};
use crate::apitypes;
use crate::boardd::{self, HotboardRequest};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::schema;
use crate::types::now_nano_ts;

pub const LOAD_POPULAR_BOARDS_R: &str = "/boards/popular";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadPopularBoardsResult {
        pub list: Slice<apitypes::BoardSummary> => List json:"list";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

pub async fn load_popular_boards_wrapper(request: ApiRequest) -> Response {
    login_required_query(load_popular_boards, NoParams {}, request).await
}

pub async fn load_popular_boards(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &NoParams,
    c: &Context,
) -> ApiResult<LoadPopularBoardsResult> {
    // get data
    let hot_boards = boardd::cli();
    let hot_boards = hot_boards.hotboard(HotboardRequest::default(), None).await;
    let hot_boards = hot_boards.or_fail(500)?.boards;

    // update to db
    let boards = deserialize_user_pb_boards_and_update_db(&hot_boards, now_nano_ts());
    let (board_summaries_db, mut user_board_info_map) = boards.await.or_fail(500)?;

    // check isRead
    let user_id = &user.user_id;
    check_user_read_board(user_id, &mut user_board_info_map, &board_summaries_db)
        .await
        .or_fail(500)?;
    check_user_fav_board(user_id, &mut user_board_info_map, &board_summaries_db, c).await?;

    Ok(LoadPopularBoardsResult::new(
        &board_summaries_db,
        &user_board_info_map,
        user_id,
    ))
}

impl LoadPopularBoardsResult {
    /// Every board must be in the map.
    pub fn new(
        board_summaries_db: &[schema::BoardSummary],
        user_board_info_map: &UserBoardInfoMap,
        user_id: &UUserID,
    ) -> Self {
        let list = board_summaries_db.iter().map(|each_db| {
            let user_board_info = &user_board_info_map[&each_db.bboard_id];
            apitypes::BoardSummary::new(each_db, "", user_board_info, &UUserID::default())
        });
        LoadPopularBoardsResult {
            list: list.collect(),
            token_user: user_id.clone(),
        }
    }
}
