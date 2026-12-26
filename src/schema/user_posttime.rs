use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::{NanoTS, now_nano_ts};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserPosttime {
        pub user_id: UUserID => UserID bson: "user_id";
        pub posttime: isize => Posttime bson: "postitme";
        pub posttime_update_nano_ts: NanoTS => PosttimeUpdateNanoTS bson: "posttime_update_nano_ts";
    }
}

pub async fn update_user_posttime(user_id: &UUserID, post_time: isize) -> Result<()> {
    let now = now_nano_ts();
    let query = bson_m! {
        USER_USER_ID_B => *user_id,
        USER_POSTTIME_UPDATE_NANO_TS_B => bson_m! { "$lt" => now },
    };
    let update = bson_m! {
        USER_POSTTIME_B => post_time,
        USER_POSTTIME_UPDATE_NANO_TS_B => now,
    };
    USER_C.get().update_one_only(&query, &update).await?;
    Ok(())
}
