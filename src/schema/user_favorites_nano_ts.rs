use super::*;
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;

/// `init` does not open it, as in Go.
pub static USER_FAVORITES_NANO_TS_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserFavoritesNanoTS {
        pub user_id: UUserID => UserID bson: "user_id";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

pub const USER_FAVORITES_NANO_TS_USER_ID_B: &str = "user_id";
pub const USER_FAVORITES_NANO_TS_UPDATE_NANO_TS_B: &str = "update_nano_ts";
