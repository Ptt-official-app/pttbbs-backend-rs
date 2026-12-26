use super::*;
use crate::go_struct;
use crate::pttbbs::bbs::{BBoardID, UUserID};
use crate::types::NanoTS;

pub static BOARD_BANUSER_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    /// 板的水桶名單 (不可 po 文)
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardBanUser {
        pub board_id: BBoardID => BoardID bson: "bid";
        pub user_id: UUserID => UserID bson: "user_id";
        pub end_nano_ts: NanoTS => EndNanoTS bson: "end_nano_ts";
        pub poster_id: UUserID => PosterID bson: "poster_id";
        pub reason: String => Reason bson: "reason";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}
