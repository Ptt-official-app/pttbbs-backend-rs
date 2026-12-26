use mongodb::bson::doc;

use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardIsPopular {
        pub bboard_id: BBoardID => BBoardID bson: "bid";

        pub is_popular: bool => IsPopular bson: "is_popular";
    }
}

pub async fn get_board_is_popular(board_id: &BBoardID) -> Result<BoardIsPopular> {
    let query = bson_m! { BOARD_BBOARD_ID_B => *board_id };
    let fields = get_fields::<Board, BoardIsPopular>();
    BOARD_C.get().find_one(&query, Some(&fields)).await
}

pub async fn reset_board_is_popular() -> Result<()> {
    let filter = bson_m! { BOARD_IS_POPULAR_B => true };
    let update = bson_m! { BOARD_IS_POPULAR_B => false };
    BOARD_C.get().update_many_only(&filter, &update).await?;
    Ok(())
}

pub async fn get_popular_board_summaries() -> Result<Slice<BoardSummary>> {
    let query = bson_m! { BOARD_IS_POPULAR_B => true };
    let sort_opts = doc! { BOARD_NUSER_B: -1 };
    let fields = get_fields::<Board, BoardSummary>();
    let board_c = BOARD_C.get();
    board_c
        .find(&query, 0, Some(&fields), Some(sort_opts))
        .await
}
