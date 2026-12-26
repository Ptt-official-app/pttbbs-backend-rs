use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_ASCENDING, DEFAULT_MAX_LIST, ERR_INVALID_LIMIT,
    Failure, OrFail, UserBoardInfoMap, UserInfo, bid_to_board_id, board_id_err_to_status_code,
    check_user_board_perm_readable, check_user_read_board, get_board_summary_map_from_bids,
    is_valid_limit, login_required_path_query, to_board_list,
};
use crate::apitypes;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::{BSORT_BY_CLASS, BSORT_BY_NAME, BSortBy, Bid};
use crate::schema::{BoardSummary, get_board_bids_by_cls_id};

pub const LOAD_CLASS_BOARDS_R: &str = "/cls/:clsid";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadClassBoardsParams {
        pub start_idx: String => StartIdx json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub sort_by: BSortBy => SortBy json:"sortby,omitzero" form:"sortby,omitempty" url:"sortby,omitempty";

        pub ascending: bool => Ascending json:"asc,omitzero" form:"asc,omitempty" url:"asc,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadClassBoardsPath {
        pub cls_id: Bid => ClsID uri:"clsid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadClassBoardsResult {
        pub list: Slice<Option<apitypes::BoardSummary>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

impl LoadClassBoardsParams {
    pub fn new() -> Self {
        LoadClassBoardsParams {
            ascending: DEFAULT_ASCENDING,
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        }
    }
}

pub async fn load_class_boards_wrapper(request: ApiRequest) -> Response {
    let (params, path) = (LoadClassBoardsParams::new(), Default::default());
    login_required_path_query(load_class_boards, params, path, request).await
}

pub async fn load_class_boards(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadClassBoardsParams,
    path: &LoadClassBoardsPath,
    c: &Context,
) -> ApiResult<LoadClassBoardsResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    let board_id = bid_to_board_id(path.cls_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;

    // is board-valid-user
    check_user_board_perm_readable(user, &board_id)
        .await
        .or_fail(403)?;

    let user_id = &user.user_id;
    let (board_summaries_db, user_board_info_map, next_idx) =
        load_class_boards_core(user_id, path.cls_id, params, c).await?;

    let is_by_class = params.sort_by == BSORT_BY_CLASS;
    Ok(LoadClassBoardsResult {
        list: to_board_list(&board_summaries_db, &user_board_info_map, is_by_class),
        next_idx,

        token_user: user_id.clone(),
    })
}

/// `loadClassBoards`: the boards that the user may see, and the index of the next one. Goes on until
/// there are enough of them, or no more bids can be read. A returned failure has the status 500.
async fn load_class_boards_core(
    user_id: &UUserID,
    cls_id: Bid,
    params: &LoadClassBoardsParams,
    c: &Context,
) -> ApiResult<(Vec<BoardSummary>, UserBoardInfoMap, String)> {
    let &LoadClassBoardsParams {
        sort_by,
        ascending,
        max: limit,
        ..
    } = params;
    let mut board_summaries_db = Vec::new();
    let mut user_board_info_map = UserBoardInfoMap::new();
    let mut next_idx = params.start_idx.clone();

    let mut is_end_loop = false;
    let mut remaining = limit as usize;
    while remaining > 0 && !is_end_loop {
        // with one more to know the next one
        let board_bids =
            get_board_bids_by_cls_id(cls_id, &next_idx, ascending, limit + 1, sort_by).await;
        let Ok(board_bids) = board_bids else {
            break;
        };
        let mut board_bids = board_bids.to_vec();
        if board_bids.len() <= limit as usize {
            is_end_loop = true;
            next_idx = String::new();
        } else if let Some(next) = board_bids.pop() {
            set_next_idx(
                &mut next_idx,
                sort_by,
                &next.idx_by_name,
                &next.idx_by_class,
            );
        }
        if board_bids.is_empty() {
            break;
        }

        // is-valid
        let bids: Slice<Bid> = board_bids.iter().map(|each| each.bid).collect();
        let boards = get_board_summary_map_from_bids(user_id, bids.clone(), c).await;
        let (board_summary_map, each_user_board_info_map) =
            boards.map_err(|failure| failure.with_status(500))?;
        let valid_boards = bids.iter().filter_map(|bid| board_summary_map.get(bid));
        let mut valid_boards: Vec<_> = valid_boards.cloned().collect();

        if let Some(next) = valid_boards.get(remaining) {
            set_next_idx(
                &mut next_idx,
                sort_by,
                &next.idx_by_name,
                &next.idx_by_class,
            );
            valid_boards.truncate(remaining);
        }

        remaining -= valid_boards.len();
        board_summaries_db.append(&mut valid_boards);
        user_board_info_map.extend(each_user_board_info_map);
    }

    // check isRead
    check_user_read_board(user_id, &mut user_board_info_map, &board_summaries_db)
        .await
        .or_fail(500)?;

    Ok((board_summaries_db, user_board_info_map, next_idx))
}

/// Stays the same for another order.
fn set_next_idx(next_idx: &mut String, sort_by: BSortBy, by_name: &str, by_class: &str) {
    match sort_by {
        BSORT_BY_NAME => *next_idx = by_name.to_string(),
        BSORT_BY_CLASS => *next_idx = by_class.to_string(),
        _ => {}
    }
}
