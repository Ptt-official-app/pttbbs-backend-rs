use std::collections::{BTreeMap, HashMap};

use super::{
    ApiResult, BRDNAME_BLACK_LIST_MAP, BRDNAME_WHITE_LIST_MAP, Context, ERR_BOARD_NOT_POPULAR,
    Failure, OrFail, OrFailWithStatus, UserInfo, check_user_board_perm_readable,
};
use crate::apitypes::{FBoardID, UserBoardInfo};
use crate::boardd;
use crate::db::ERR_NO_DOCUMENTS;
use crate::gocompat::Slice;
use crate::gocompat::error::{Error, Result};
use crate::pttbbs::api::{LOAD_BOARDS_BY_BIDS_R, LoadBoardsByBidsParams, LoadBoardsByBidsResult};
use crate::pttbbs::bbs::{self, BBoardID, UUserID};
use crate::pttbbs::ptttype::{
    BRD_GROUPBOARD, BRD_SYMBOLIC, Bid, NBRD_BOARD, NBRD_FOLDER, NBRD_LINE,
};
use crate::schema::{
    BoardDetail, BoardSummary, ERR_INVALID_PTT_BID, UserReadBoard, find_user_read_boards,
    get_board_id_by_pttbid, get_board_is_popular, new_board_summary_from_pb_board,
    update_board_details, update_board_summaries, update_user_read_boards,
};
use crate::types::{IS_ALL_GUEST, NanoTS, now_nano_ts};
use crate::utils::backend_post;

pub type UserBoardInfoMap = HashMap<BBoardID, UserBoardInfo>;

/// Fails for a board that guests may not see, on a site that is only for guests.
pub async fn to_board_id(fboard_id: &FBoardID) -> Result<BBoardID> {
    let board_id = fboard_id.to_bboard_id().await?;
    if IS_ALL_GUEST.get() {
        validate_board_id(&board_id).await?;
    }
    Ok(board_id)
}

/// The id of a board that the user may read, or the failure of the handler.
pub(super) async fn to_readable_board_id(
    user: &UserInfo,
    fboard_id: &FBoardID,
) -> ApiResult<BBoardID> {
    let board_id = to_board_id(fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    check_user_board_perm_readable(user, &board_id)
        .await
        .or_fail(403)?;
    Ok(board_id)
}

async fn validate_board_id(board_id: &BBoardID) -> Result<()> {
    let brdname = board_id.to_brdname();
    if is_black_listed(&brdname) {
        return Err(ERR_BOARD_NOT_POPULAR);
    }
    let white_list = BRDNAME_WHITE_LIST_MAP.get();
    if white_list.is_some_and(|list| list.get(&brdname).is_some()) {
        return Ok(());
    }
    if get_board_is_popular(board_id).await?.is_popular {
        return Ok(());
    }
    Err(ERR_BOARD_NOT_POPULAR)
}

/// A board can be in the list with `false`.
pub(super) fn is_black_listed(brdname: &String) -> bool {
    let black_list = BRDNAME_BLACK_LIST_MAP.get();
    black_list.is_some_and(|list| list.get(brdname).is_some_and(|is_invalid| *is_invalid))
}

pub async fn bid_to_board_id(bid: Bid) -> Result<BBoardID> {
    get_board_id_by_pttbid(bid).await
}

/// For the errors of [`to_board_id`] and [`bid_to_board_id`].
pub fn board_id_err_to_status_code(error: &Error) -> isize {
    if *error == ERR_NO_DOCUMENTS {
        404
    } else if *error == ERR_BOARD_NOT_POPULAR {
        403
    } else if *error == ERR_INVALID_PTT_BID {
        400
    } else {
        500
    }
}

/// go-pttbbs gives a reason only for a board that the user may not see.
fn visible_boards(
    board_summaries_b: &[Option<bbs::BoardSummary>],
) -> impl Iterator<Item = &bbs::BoardSummary> {
    let board_summaries_b = board_summaries_b.iter();
    let not_null = board_summaries_b.map(|each_b| each_b.as_ref().expect("a board is null"));
    not_null.filter(|each_b| each_b.reason == Default::default())
}

pub async fn deserialize_boards_and_update_db(
    board_summaries_b: &[Option<bbs::BoardSummary>],
    update_nano_ts: NanoTS,
) -> Result<Slice<BoardSummary>> {
    let mut board_summaries = Vec::new();
    for each_b in visible_boards(board_summaries_b) {
        board_summaries.push(BoardSummary::new(each_b, update_nano_ts).await);
    }
    update_boards(board_summaries, update_nano_ts).await
}

async fn update_boards(
    board_summaries: Vec<BoardSummary>,
    update_nano_ts: NanoTS,
) -> Result<Slice<BoardSummary>> {
    if board_summaries.is_empty() {
        return Ok(Slice::default());
    }
    update_board_summaries(&board_summaries, update_nano_ts).await?;
    Ok(board_summaries.into())
}

/// `deserializeBoardsAndUpdateDB`: also stores which of the boards the user has read.
pub async fn deserialize_user_boards_and_update_db(
    user_id: &UUserID,
    board_summaries_b: &[Option<bbs::BoardSummary>],
    update_nano_ts: NanoTS,
) -> Result<(Slice<BoardSummary>, UserBoardInfoMap)> {
    let board_summaries =
        deserialize_boards_and_update_db(board_summaries_b, update_nano_ts).await?;

    let mut user_read_boards = Vec::new();
    let mut user_board_info_map = UserBoardInfoMap::new();
    for each_b in visible_boards(board_summaries_b) {
        let user_board_info = UserBoardInfo {
            read: each_b.read,
            stat: each_b.stat_attr,
            ..Default::default()
        };
        user_board_info_map.insert(each_b.bboard_id.clone(), user_board_info);

        if each_b.read {
            user_read_boards.push(UserReadBoard {
                user_id: user_id.clone(),
                bboard_id: each_b.bboard_id.clone(),
                read_update_nano_ts: update_nano_ts,
            });
        }
    }
    update_user_read_boards(&user_read_boards, update_nano_ts).await?;

    Ok((board_summaries, user_board_info_map))
}

pub async fn deserialize_pb_boards_and_update_db(
    board_summaries_b: &[boardd::Board],
    update_nano_ts: NanoTS,
) -> Result<Slice<BoardSummary>> {
    let mut board_summaries = Vec::with_capacity(board_summaries_b.len());
    for each_b in board_summaries_b {
        board_summaries.push(new_board_summary_from_pb_board(each_b, update_nano_ts).await);
    }
    update_boards(board_summaries, update_nano_ts).await
}

/// `deserializePBBoardsAndUpdateDB`: also tells which of the boards are folders.
pub async fn deserialize_user_pb_boards_and_update_db(
    board_summaries_b: &[boardd::Board],
    update_nano_ts: NanoTS,
) -> Result<(Slice<BoardSummary>, UserBoardInfoMap)> {
    let board_summaries =
        deserialize_pb_boards_and_update_db(board_summaries_b, update_nano_ts).await?;

    let user_board_info = |each: &BoardSummary| UserBoardInfo {
        stat: if each.brd_attr.has_perm(BRD_GROUPBOARD) {
            NBRD_FOLDER
        } else {
            NBRD_BOARD
        },
        ..Default::default()
    };
    let user_board_info_map = board_summaries
        .iter()
        .map(|each| (each.bboard_id.clone(), user_board_info(each)))
        .collect();
    Ok((board_summaries, user_board_info_map))
}

/// Skips the boards with a reason, like [`deserialize_boards_and_update_db`].
pub async fn deserialize_board_details_and_update_db(
    board_details_b: &[Option<bbs::BoardDetail>],
    update_nano_ts: NanoTS,
) -> Result<Slice<BoardDetail>> {
    let mut board_details = Vec::new();
    for each_b in board_details_b {
        let each_b = each_b.as_ref().expect("a board is null");
        if each_b.reason == Default::default() {
            board_details.push(BoardDetail::new(each_b, update_nano_ts).await);
        }
    }
    if board_details.is_empty() {
        return Ok(Slice::default());
    }
    update_board_details(&board_details, update_nano_ts).await?;
    Ok(board_details.into())
}

/// The place for a check of the user. There is none, so every user is valid.
pub fn is_board_valid_user(_board_id: &BBoardID, _user_id: &UUserID) -> ApiResult<bool> {
    Ok(true)
}

/// The place for a check of the user. There is none, so every board is valid.
pub fn is_board_summaries_valid_user(
    board_summaries: Slice<BoardSummary>,
    _user_id: &UUserID,
) -> Result<Slice<BoardSummary>> {
    Ok(board_summaries.into_iter().collect())
}

pub async fn get_board_summary_map_from_bids(
    user_id: &UUserID,
    bids: Slice<Bid>,
    c: &Context,
) -> ApiResult<(HashMap<Bid, BoardSummary>, UserBoardInfoMap)> {
    // backend get boards by bids
    let params = LoadBoardsByBidsParams { bids };
    let result_b = backend_post(c.request(), LOAD_BOARDS_BY_BIDS_R, &params, BTreeMap::new());
    let result_b: LoadBoardsByBidsResult = result_b.await.or_fail_with_status()?;

    // update to db
    let boards = deserialize_user_boards_and_update_db(user_id, &result_b.boards, now_nano_ts());
    let (board_summaries, user_board_info_map) = boards.await.or_fail(500)?;

    let board_summaries = board_summaries.into_iter();
    let board_summary_map = board_summaries.map(|each| (each.bid, each)).collect();
    Ok((board_summary_map, user_board_info_map))
}

/// Sets `read` of the boards that the user has read. Every board must be in the map.
///
/// https://github.com/ptt/pttbbs/blob/master/mbbsd/board.c#L953
pub async fn check_user_read_board(
    user_id: &UUserID,
    user_board_info_map: &mut UserBoardInfoMap,
    the_list: &[BoardSummary],
) -> Result<()> {
    let mut last_post_times = HashMap::new();
    let mut query_board_ids = Vec::new();
    for each in the_list {
        let info = &user_board_info_map[&each.bboard_id];
        let is_not_board = info.stat.0 & (NBRD_LINE.0 | NBRD_FOLDER.0) != 0
            || each.brd_attr.has_perm(BRD_GROUPBOARD | BRD_SYMBOLIC);
        if is_not_board || info.read || each.total == 0 {
            continue;
        }

        // check with read-time
        last_post_times.insert(&each.bboard_id, each.last_post_time);
        query_board_ids.push(each.bboard_id.clone());
    }

    // no need to update db, because we don't read the newest yet.
    // the read flag is set based on the existing update time in the db.
    for each in find_user_read_boards(user_id, &query_board_ids.into()).await? {
        let last_post_time = last_post_times.get(&each.bboard_id);
        let info = user_board_info_map.get_mut(&each.bboard_id);
        if let (Some(last_post_time), Some(info)) = (last_post_time, info) {
            info.read = each.read_update_nano_ts > *last_post_time;
        }
    }
    Ok(())
}
