use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;

use super::{
    AddFavoriteResult, ApiResult, Context, ERR_INVALID_FAV, ERR_INVALID_PARAMS, Failure,
    MAX_USER_FAVORITES_BUF_SIZE, OrFail, OrFailWithStatus, UserBoardInfoMap, check_user_read_board,
    get_board_summary_map_from_bids,
};
use crate::apitypes;
use crate::fav::{Fav, FavMut};
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::gocompat::strconv::atoi;
use crate::pttbbs::api::{
    GET_FAV_R, GetFavoritesParams, GetFavoritesResult, WRITE_FAV_R, WriteFavoritesParams,
    WriteFavoritesResult,
};
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptt::fav::FAVT_BOARD;
use crate::pttbbs::ptttype::Bid;
use crate::schema::{
    BoardSummary, ERR_NO_MATCH, LevelIdx, N_USER_FAVORITES_DOUBLE_BUFFER, UserFavorites,
    UserFavoritesMeta, fav_to_user_favorites, get_all_user_favorites,
    get_user_favorite_ids_by_pttbids, get_user_favorites, get_user_favorites_meta,
    update_user_favorites, update_user_favorites_meta, user_favorites_to_fav,
};
use crate::types::{NanoTS, now_nano_ts, time4_to_nano_ts};
use crate::utils::{backend_get, backend_post_nullable, merge_url};

/// The favorites from `start_idx`, and the index of the next one or an empty string.
pub async fn try_get_user_favorites(
    user_id: &UUserID,
    level_idx: &LevelIdx,
    start_idx: &str,
    ascending: bool,
    limit: isize,
    c: &Context,
) -> ApiResult<(Slice<UserFavorites>, String)> {
    let start_idx = if start_idx.is_empty() {
        0
    } else {
        atoi(start_idx).map_err(|_| Failure::new(400, ERR_INVALID_PARAMS))?
    };

    let (double_buffer_idx, mtime) = try_get_user_favorites_core(user_id, c).await?;

    // get db, with one more to know the next one
    let user_favorites = get_user_favorites(
        user_id,
        double_buffer_idx,
        level_idx,
        start_idx,
        ascending,
        limit + 1,
        mtime,
    );
    let user_favorites = user_favorites.await.or_fail(500)?;
    if user_favorites.len() as isize <= limit {
        return Ok((user_favorites, String::new()));
    }

    let (user_favorites, next) = user_favorites.split_at(limit as usize);
    let next_idx = match next[0].idx {
        idx if idx >= 0 => idx.to_string(),
        _ => String::new(),
    };
    Ok((user_favorites.to_vec().into(), next_idx))
}

/// Brings the favorites in the db up to date. Returns the buffer with them and their time.
pub async fn try_get_user_favorites_core(
    user_id: &UUserID,
    c: &Context,
) -> ApiResult<(isize, NanoTS)> {
    // user-favorites-meta
    let meta = get_user_favorites_meta(user_id).await.or_fail(500)?;
    let (current_buffer_idx, db_mtime, new_buffer_idx) = match &meta {
        Some(meta) => {
            let next = (meta.double_buffer_idx + 1) % N_USER_FAVORITES_DOUBLE_BUFFER;
            (meta.double_buffer_idx, meta.mtime, next)
        }
        None => (0, NanoTS(0), 0),
    };

    // backend get user-favorites
    let params = GetFavoritesParams {
        retrieve_ts: db_mtime.to_time4(),
    };
    let url = merge_url(&HashMap::from([("uid", user_id.0.clone())]), GET_FAV_R);
    let result_b = backend_get(c.request(), &url, &params, BTreeMap::new()).await;
    let result_b: GetFavoritesResult = result_b.or_fail_with_status()?;

    // check mtime
    let backend_mtime = time4_to_nano_ts(result_b.mtime);
    if backend_mtime <= db_mtime {
        return Ok((current_buffer_idx, db_mtime));
    }

    let content = &result_b.content;
    deserialize_user_favorites_and_update_db(user_id, backend_mtime, content, new_buffer_idx)
        .await
        .or_fail(500)?;
    Ok((new_buffer_idx, backend_mtime))
}

/// Every failure has the status 500.
pub async fn try_get_all_user_favorites(
    user_id: &UUserID,
    c: &Context,
) -> ApiResult<(UserFavoritesMeta, Slice<UserFavorites>)> {
    let updated = try_get_user_favorites_core(user_id, c).await;
    updated.map_err(|failure| failure.with_status(500))?;
    get_all_user_favorites_from_db(user_id).await.or_fail(500)
}

pub async fn get_all_user_favorites_from_db(
    user_id: &UUserID,
) -> Result<(UserFavoritesMeta, Slice<UserFavorites>)> {
    let Some(meta) = get_user_favorites_meta(user_id).await? else {
        let meta = UserFavoritesMeta {
            user_id: user_id.clone(),
            ..Default::default()
        };
        return Ok((meta, Vec::new().into()));
    };
    let user_favorites = get_all_user_favorites(user_id, meta.double_buffer_idx, meta.mtime);
    let user_favorites = user_favorites.await?;
    Ok((meta, user_favorites))
}

/// The favorites of the user, to change them. Every failure has the status 500.
pub(super) async fn get_root_fav(user_id: &UUserID, c: &Context) -> ApiResult<Fav> {
    let (meta, mut user_favorites) = try_get_all_user_favorites(user_id, c).await?;
    user_favorites_to_fav(&meta.folder_meta, &mut user_favorites, 0).or_fail(500)
}

pub(super) fn locate_level<'a>(root_fav: &'a mut Fav, level_idx: &LevelIdx) -> Result<FavMut<'a>> {
    root_fav.locate_fav(&level_idx.0.split(':').collect::<Vec<_>>())
}

async fn deserialize_user_favorites_and_update_db(
    user_id: &UUserID,
    mtime: NanoTS,
    content_with_version: &[u8],
    double_buffer_idx: isize,
) -> Result<()> {
    let update_nano_ts = now_nano_ts();
    let content = content_with_version.get(2..).ok_or(ERR_INVALID_FAV)?;
    let mut f = Fav::read_favrec(&mut Cursor::new(content))?;

    let (meta, user_favorites) =
        fav_to_user_favorites(&mut f, user_id, double_buffer_idx, update_nano_ts, mtime);
    update_user_favorites(
        user_id,
        double_buffer_idx,
        &user_favorites,
        mtime,
        update_nano_ts,
    )
    .await?;

    match update_user_favorites_meta(&meta).await {
        // ok if data is out-dated.
        Err(e) if e == ERR_NO_MATCH => Ok(()),
        updated => updated,
    }
}

pub async fn try_get_board_summary_map_from_user_favorites(
    user_id: &UUserID,
    user_favorites: &[UserFavorites],
    c: &Context,
) -> ApiResult<(HashMap<Bid, BoardSummary>, UserBoardInfoMap)> {
    let bids = bids_in_user_favorites(user_favorites);
    get_board_summary_map_from_bids(user_id, bids, c).await
}

fn bids_in_user_favorites(user_favorites: &[UserFavorites]) -> Slice<Bid> {
    let boards = user_favorites.iter();
    let boards = boards.filter(|each| each.the_type == FAVT_BOARD);
    boards.map(|each| Bid(each.the_id as i32)).collect()
}

pub async fn try_write_fav(the_fav: &Fav, user_id: &UUserID, c: &Context) -> ApiResult<()> {
    let mut content = Vec::with_capacity(MAX_USER_FAVORITES_BUF_SIZE);
    the_fav.write_favrec(&mut content).or_fail(500)?;

    let params = WriteFavoritesParams {
        content: content.into(),
    };
    let url = merge_url(&HashMap::from([("uid", user_id.0.clone())]), WRITE_FAV_R);
    let result_b = backend_post_nullable(c.request(), &url, &params, BTreeMap::new()).await;
    let _: Option<WriteFavoritesResult> = result_b.or_fail_with_status()?;
    Ok(())
}

/// Sets `fav` of the favorite boards. Every failure has the status 500.
pub async fn check_user_fav_board(
    user_id: &UUserID,
    user_board_info_map: &mut UserBoardInfoMap,
    board_summaries: &[BoardSummary],
    c: &Context,
) -> ApiResult<()> {
    let favorites = try_get_user_favorites_core(user_id, c).await;
    let (double_buffer_idx, mtime) = favorites.map_err(|failure| failure.with_status(500))?;

    let pttbids: Slice<Bid> = board_summaries.iter().map(|each| each.bid).collect();
    let board_ids = board_summaries
        .iter()
        .map(|each| (each.bid, &each.bboard_id));
    let board_ids: HashMap<_, _> = board_ids.collect();

    let user_favorite_ids =
        get_user_favorite_ids_by_pttbids(user_id, double_buffer_idx, &pttbids, mtime);
    for each in user_favorite_ids.await.or_fail(500)? {
        if let Some(board_id) = board_ids.get(&Bid(each.the_id as i32)) {
            let user_board_info = user_board_info_map.get_mut(*board_id);
            user_board_info.expect("the board has no info").fav = true;
        }
    }
    Ok(())
}

/// Writes the favorites after something was added at `start_idx`, and returns what was added.
pub async fn post_add_favorite(
    user_id: &UUserID,
    root_fav: &Fav,
    level_idx: &LevelIdx,
    start_idx: usize,
    c: &Context,
    is_board: bool,
) -> ApiResult<AddFavoriteResult> {
    try_write_fav(root_fav, user_id, c).await?;

    let start_idx = start_idx.to_string();
    let user_favorites = try_get_user_favorites(user_id, level_idx, &start_idx, true, 1, c);
    let (user_favorites, _) = user_favorites.await?;
    let [new_favorite] = &*user_favorites else {
        return Err(Failure::new(500, ERR_INVALID_FAV));
    };
    if !is_board {
        return Ok(apitypes::BoardSummary::from_user_favorites(
            user_id,
            new_favorite,
            None,
        ));
    }

    let (board_summary_map, mut user_board_info_map) =
        try_get_board_summary_map_from_user_favorites(user_id, &user_favorites, c).await?;
    let board_summaries: Vec<BoardSummary> = board_summary_map.values().cloned().collect();
    check_user_read_board(user_id, &mut user_board_info_map, &board_summaries)
        .await
        .or_fail(500)?;

    let board = board_summary_map.get(&Bid(new_favorite.the_id as i32));
    let board = board.and_then(|board| Some((board, user_board_info_map.get(&board.bboard_id)?)));
    let board = board.ok_or(Failure::new(500, ERR_INVALID_FAV))?;
    let summary = apitypes::BoardSummary::from_user_favorites(user_id, new_favorite, Some(board));
    let mut summary = summary.expect("the favorite is of an unknown type");
    summary.token_user = user_id.clone();
    Ok(Some(summary))
}
