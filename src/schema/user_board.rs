use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{BBoardID, UUserID};
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

pub static USER_BOARD_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    /// 已讀板紀錄
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserBoard {
        pub user_id: UUserID => UserID bson: "user_id";
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub read_update_nano_ts: NanoTS => ReadUpdateNanoTS bson: "update_nano_ts";

        pub board_friend: bool => BoardFriend bson: "board_friend";
        pub board_friend_update_nano_ts: NanoTS => BoardFriendUpdateNanoTS
            bson: "board_friend_update_nano_ts";

        /// 水桶
        pub board_bucket_expire_nano_ts: NanoTS => BoardBucketExpireNanoTS
            bson: "board_bucket_expire_nano_ts";
        pub board_bucket_reason: String => BoardBucketReason bson: "board_bucket_reason";
        pub board_bucket_update_nano_ts: NanoTS => BoardBucketUpdateNanoTS
            bson: "board_bucket_update_nano_ts";

        /// 不看這個板
        pub board_blocked: bool => BoardBlocked bson: "board_blocked";
        pub board_blocked_reason: String => BoardBlockedReason bson: "board_blocked_reason";
        pub board_blocked_update_nano_ts: NanoTS => BoardBlockedUpdateNanoTS
            bson: "board_blocked_update_nano_ts";

        /// 檢舉這個板
        pub board_reported: bool => BoardReported bson: "board_reported";
        pub board_reported_reason: String => BoardReportedReason bson: "board_reported_reason";
        pub board_reported_update_nano_ts: NanoTS => BoardReportedUpdateNanoTS
            bson: "board_reported_update_nano_ts";
    }
}

pub const USER_BOARD_USER_ID_B: &str = "user_id";
pub const USER_BOARD_BBOARD_ID_B: &str = "bid";
pub const USER_BOARD_READ_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub const USER_BOARD_BOARD_FRIEND_B: &str = "board_friend";
pub const USER_BOARD_BOARD_FRIEND_UPDATE_NANO_TS_B: &str = "board_friend_update_nano_ts";

pub const USER_BOARD_BOARD_BUCKET_B: &str = "";
pub const USER_BOARD_BOARD_BUCKET_REASON_B: &str = "board_bucket_reason";
pub const USER_BOARD_BOARD_BUCKET_UPDATE_NANO_TS_B: &str = "board_bucket_update_nano_ts";

pub const USER_BOARD_BOARD_BLOCKED_B: &str = "board_blocked";
pub const USER_BOARD_BOARD_BLOCKED_REASON_B: &str = "board_blocked_reason";
pub const USER_BOARD_BOARD_BLOCKED_UPDATE_NANO_TS_B: &str = "board_blocked_update_nano_ts";

pub const USER_BOARD_BOARD_REPORTED_B: &str = "board_reported";
pub const USER_BOARD_BOARD_REPORTED_REASON_B: &str = "board_reported_reason";
pub const USER_BOARD_BOARD_REPORTED_UPDATE_NANO_TS_B: &str = "board_reported_update_nano_ts";

pub(super) fn assert_user_board_fields() -> Result<()> {
    assert_fields::<UserBoard, UserReadBoard>()?;
    assert_fields::<UserBoard, UserReadBoardQuery>()
}

/// A board without a record gives one that only has the ids.
pub async fn find_user_board(user_id: &UUserID, board_id: &BBoardID) -> Result<UserBoard> {
    let query = bson_m! {
        USER_BOARD_USER_ID_B => *user_id,
        USER_BOARD_BBOARD_ID_B => *board_id,
    };
    let found = none_if_no_documents(USER_BOARD_C.get().find_one(&query, None).await)?;
    Ok(found.unwrap_or_else(|| UserBoard {
        user_id: user_id.clone(),
        bboard_id: board_id.clone(),
        ..Default::default()
    }))
}

pub async fn find_user_boards(
    user_id: &UUserID,
    board_ids: &Slice<BBoardID>,
) -> Result<Slice<UserBoard>> {
    let query = bson_m! {
        USER_BOARD_USER_ID_B => *user_id,
        USER_BOARD_BBOARD_ID_B => bson_m! { "$in" => *board_ids },
    };
    USER_BOARD_C.get().find(&query, 0, None, None).await
}
