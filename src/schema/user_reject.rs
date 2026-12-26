use super::*;
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;

pub static USER_REJECT_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    /// 壞人名單
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserReject {
        pub uuser_id: UUserID => UUserID bson: "user_id";
        pub reject_id: UUserID => RejectID bson: "reject_id";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}
