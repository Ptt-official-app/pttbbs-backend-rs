use super::board::boards_of_class;
use super::*;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::ptttype::{BSortBy, Bid};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardBid {
        pub bid: Bid => Bid bson: "pttbid";

        pub idx_by_name: String => IdxByName bson: "pttidxname";
        pub idx_by_class: String => IdxByClass bson: "pttidxclass";
    }
}

pub async fn get_board_bids_by_cls_id(
    cls_id: Bid,
    start_idx: &str,
    is_asc: bool,
    limit: isize,
    sort_by: BSortBy,
) -> Result<Slice<BoardBid>> {
    let (query, sort_opts) = boards_of_class(cls_id, start_idx, is_asc, sort_by);
    let fields = get_fields::<Board, BoardBid>();
    let board_c = BOARD_C.get();
    board_c
        .find(&query, limit as i64, Some(&fields), Some(sort_opts))
        .await
}
