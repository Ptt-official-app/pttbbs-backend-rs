use std::collections::HashMap;

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_ASCENDING, DEFAULT_MAX_LIST, ERR_INVALID_LIMIT,
    ERR_INVALID_USER, Failure, OrFail, UserBoardInfoMap, UserInfo, check_user_read_board,
    is_valid_limit, login_required_path_query, try_get_board_summary_map_from_user_favorites,
    try_get_user_favorites,
};
use crate::apitypes;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptt::fav::FAVT_BOARD;
use crate::pttbbs::ptttype::Bid;
use crate::schema::{BoardSummary, LevelIdx, UserFavorites};

pub const LOAD_FAVORITE_BOARDS_R: &str = "/user/:user_id/favorites";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadFavoriteBoardsParams {
        pub level_idx: LevelIdx => LevelIdx json:"level_idx,omitempty" form:"level_idx,omitempty" url:"level_idx,omitempty";
        pub start_idx: String => StartIdx json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub ascending: bool => Ascending json:"asc,omitzero" form:"asc,omitempty" url:"asc,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadFavoriteBoardsPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }

    /// A favorite board that the user may not see is `null` in the list.
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadFavoriteBoardsResult {
        pub list: Slice<Option<apitypes::BoardSummary>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

impl LoadFavoriteBoardsParams {
    pub fn new() -> Self {
        LoadFavoriteBoardsParams {
            ascending: DEFAULT_ASCENDING,
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        }
    }
}

pub async fn load_favorite_boards_wrapper(request: ApiRequest) -> Response {
    let (params, path) = (LoadFavoriteBoardsParams::new(), Default::default());
    login_required_path_query(load_favorite_boards, params, path, request).await
}

pub async fn load_favorite_boards(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadFavoriteBoardsParams,
    path: &LoadFavoriteBoardsPath,
    c: &Context,
) -> ApiResult<LoadFavoriteBoardsResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    let user_id = &user.user_id;
    if *user_id != path.user_id {
        return Err(Failure::new(403, ERR_INVALID_USER));
    }

    let (user_favorites_db, next_idx) = try_get_user_favorites(
        user_id,
        &params.level_idx,
        &params.start_idx,
        params.ascending,
        params.max,
        c,
    )
    .await?;

    let (board_summary_map_db, mut user_board_info_map) =
        try_get_board_summary_map_from_user_favorites(user_id, &user_favorites_db, c).await?;

    let board_summaries_db: Vec<BoardSummary> = board_summary_map_db.values().cloned().collect();
    check_user_read_board(user_id, &mut user_board_info_map, &board_summaries_db)
        .await
        .or_fail(500)?;

    for each in user_board_info_map.values_mut() {
        each.fav = true;
    }

    let list = user_favorites_db.iter();
    let list = list
        .map(|each| to_favorite_board(user_id, each, &board_summary_map_db, &user_board_info_map));
    Ok(LoadFavoriteBoardsResult {
        list: list.collect(),
        next_idx,

        token_user: user_id.clone(),
    })
}

fn to_favorite_board(
    user_id: &UUserID,
    user_favorite: &UserFavorites,
    board_summary_map_db: &HashMap<Bid, BoardSummary>,
    user_board_info_map: &UserBoardInfoMap,
) -> Option<apitypes::BoardSummary> {
    let board = if user_favorite.the_type == FAVT_BOARD {
        let board_summary_db = board_summary_map_db.get(&Bid(user_favorite.the_id as i32))?;
        let user_board_info = user_board_info_map.get(&board_summary_db.bboard_id)?;
        Some((board_summary_db, user_board_info))
    } else {
        None
    };
    let summary = apitypes::BoardSummary::from_user_favorites(user_id, user_favorite, board);
    let mut summary = summary.expect("the favorite is of an unknown type");
    summary.token_user = UUserID::default();
    Some(summary)
}
