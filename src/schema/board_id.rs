use mongodb::bson::doc;

use super::utils::not_exists;
use super::*;
use crate::db::M;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::pttbbs::ptttype::Bid;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardID {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub brdname: String => Brdname bson: "brdname";
    }
}

pub async fn get_board_id(brdname: &str) -> Result<BBoardID> {
    let query = bson_m! { BOARD_BRDNAME_B => brdname.to_string() };
    let board_id = find_board_id(&query).await;
    board_id.inspect_err(|e| tracing::warn!("unable to find the board: {brdname}: e: {e}"))
}

/// Err: `ERR_INVALID_PTT_BID` if the bid is 0.
pub async fn get_board_id_by_pttbid(bid: Bid) -> Result<BBoardID> {
    if bid == Bid(0) {
        return Err(ERR_INVALID_PTT_BID);
    }
    let query = bson_m! { BOARD_BID_B => bid };
    let board_id = find_board_id(&query).await;
    board_id.inspect_err(|e| tracing::warn!("unable to find the board: bid: {}: e: {e}", bid.0))
}

async fn find_board_id(query: &M) -> Result<BBoardID> {
    let fields = get_fields::<Board, BoardID>();
    let result: BoardID = BOARD_C.get().find_one(query, Some(&fields)).await?;
    Ok(result.bboard_id)
}

pub async fn get_board_ids(
    start_brdname: &str,
    descending: bool,
    limit: isize,
    with_deleted: bool,
) -> Result<Slice<BoardID>> {
    let mut query = M::default();
    if !start_brdname.is_empty() {
        let the_dir = if descending { "$lte" } else { "$gte" };
        query.set(
            BOARD_BRDNAME_B,
            &bson_m! { the_dir => start_brdname.to_string() },
        );
    }
    if !with_deleted {
        query.set(BOARD_IS_DELETED_B, &not_exists());
    }
    let sort_opts = doc! { BOARD_BRDNAME_B: if descending { -1 } else { 1 } };

    let fields = get_fields::<Board, BoardID>();
    let board_c = BOARD_C.get();
    board_c
        .find(&query, limit as i64, Some(&fields), Some(sort_opts))
        .await
}
