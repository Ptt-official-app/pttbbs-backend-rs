use super::*;
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;

pub static USER_FRIEND_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    /// 朋友名單
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserFriend {
        pub user_id: UUserID => UserID bson: "user_id";
        pub friend_id: UUserID => FriendID bson: "friend_id";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}
