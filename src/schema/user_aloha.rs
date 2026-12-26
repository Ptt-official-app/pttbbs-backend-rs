use super::*;
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;

pub static USER_ALOHA_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserAloha {
        /// 上站通知名單
        pub user_id: UUserID => UserID bson: "user_id";
        pub aloha_id: UUserID => AlohaID bson: "aloha_id";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}
