use std::collections::BTreeMap;

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_ASCENDING, DEFAULT_MAX_LIST, ERR_INVALID_LIMIT,
    Failure, OrFail, OrFailWithStatus, UserBoardInfoMap, UserInfo, check_user_fav_board,
    check_user_read_board, deserialize_user_boards_and_update_db, is_valid_limit,
    login_required_query,
};
use crate::apitypes;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::UUserID;
use crate::schema;
use crate::types::{now_nano_ts, utf8_to_big5};
use crate::utils::backend_get;

pub const LOAD_GENERAL_BOARDS_R: &str = "/boards";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralBoardsParams {
        pub title: String => Title json:"title,omitempty" form:"title,omitempty" url:"title,omitempty";
        pub keyword: String => Keyword json:"keyword,omitempty" form:"keyword,omitempty" url:"keyword,omitempty";
        pub start_idx: String => StartIdx json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub ascending: bool => Ascending json:"asc,omitzero" form:"asc,omitempty" url:"asc,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }

    /// A board without a [`UserBoardInfo`](apitypes::UserBoardInfo) is `null` in the list.
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralBoardsResult {
        pub list: Slice<Option<apitypes::BoardSummary>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

impl LoadGeneralBoardsParams {
    pub fn new() -> Self {
        LoadGeneralBoardsParams {
            ascending: DEFAULT_ASCENDING,
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        }
    }
}

pub async fn load_general_boards_wrapper(request: ApiRequest) -> Response {
    login_required_query(load_general_boards, LoadGeneralBoardsParams::new(), request).await
}

pub async fn load_general_boards(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadGeneralBoardsParams,
    c: &Context,
) -> ApiResult<LoadGeneralBoardsResult> {
    load_general_boards_core(user, params, c, pttbbsapi::LOAD_GENERAL_BOARDS_R).await
}

pub(super) async fn load_general_boards_core(
    user: &UserInfo,
    params: &LoadGeneralBoardsParams,
    c: &Context,
    url: &str,
) -> ApiResult<LoadGeneralBoardsResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    // backend load-general-boards
    let params_b = pttbbsapi::LoadGeneralBoardsParams {
        start_idx: params.start_idx.clone(),
        title: utf8_to_big5(&params.title),
        keyword: utf8_to_big5(&params.keyword),
        n_boards: params.max,
        asc: params.ascending,
        ..Default::default()
    };
    let result_b = backend_get(c.request(), url, &params_b, BTreeMap::new()).await;
    let result_b = result_b.or_fail_with_status()?;

    post_load_boards(&user.user_id, &result_b, url, c).await
}

pub(super) async fn post_load_boards(
    user_id: &UUserID,
    result_b: &pttbbsapi::LoadGeneralBoardsResult,
    url: &str,
    c: &Context,
) -> ApiResult<LoadGeneralBoardsResult> {
    // update to db
    let boards = deserialize_user_boards_and_update_db(user_id, &result_b.boards, now_nano_ts());
    let (board_summaries_db, mut user_board_info_map) = boards.await.or_fail(500)?;

    // check isRead
    check_user_read_board(user_id, &mut user_board_info_map, &board_summaries_db)
        .await
        .or_fail(500)?;
    check_user_fav_board(user_id, &mut user_board_info_map, &board_summaries_db, c).await?;

    let is_by_class = url == pttbbsapi::LOAD_GENERAL_BOARDS_BY_CLASS_R;
    Ok(LoadGeneralBoardsResult {
        list: to_board_list(&board_summaries_db, &user_board_info_map, is_by_class),
        next_idx: result_b.next_idx.clone(),

        token_user: user_id.clone(),
    })
}

/// The list of `NewLoadGeneralBoardsResult` and `NewLoadClassBoardsResult`.
pub(super) fn to_board_list(
    board_summaries_db: &[schema::BoardSummary],
    user_board_info_map: &UserBoardInfoMap,
    is_by_class: bool,
) -> Slice<Option<apitypes::BoardSummary>> {
    let list = board_summaries_db.iter().map(|each_db| {
        let idx = if is_by_class {
            &each_db.idx_by_class
        } else {
            &each_db.idx_by_name
        };
        let user_board_info = user_board_info_map.get(&each_db.bboard_id)?;
        let user_id = UUserID::default();
        Some(apitypes::BoardSummary::new(
            each_db,
            idx,
            user_board_info,
            &user_id,
        ))
    });
    list.collect()
}
