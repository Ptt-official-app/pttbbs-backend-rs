use super::*;
use crate::go_struct;
use crate::pttbbs::bbs::{BBoardID, UUserID};
use crate::types::NanoTS;

pub static BOARD_FRIEND_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    /// 可看見板的名單
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardFriend {
        pub board_id: BBoardID => BoardID bson: "bid";
        pub user_id: UUserID => UserID bson: "user_id";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}
