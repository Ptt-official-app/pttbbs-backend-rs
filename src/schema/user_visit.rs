use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::{NanoTS, now_nano_ts};
use crate::{bson_m, go_struct};

pub static USER_VISIT_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserVisit {
        pub user_id: UUserID => UserID bson: "user_id";
        pub action: String => Action bson: "action";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

pub const USER_VISIT_USER_ID_B: &str = "user_id";
pub const USER_VISIT_ACTION_B: &str = "action";
pub const USER_VISIT_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub async fn update_user_visit(user_visit: &UserVisit) -> Result<()> {
    let query = bson_m! { USER_VISIT_USER_ID_B => user_visit.user_id };
    USER_VISIT_C.get().update(&query, user_visit).await?;
    Ok(())
}

/// count recent 10 mins users who are calling login_required_api
pub async fn calculate_all_user_visit_counts() -> Result<i64> {
    let start = NanoTS(now_nano_ts().0 + TIME_CALC_ALL_USER_VISIT_COUNTS.0);
    let query = bson_m! { USER_VISIT_UPDATE_NANO_TS_B => bson_m! { "$gte" => start } };
    USER_VISIT_C.get().count(&query, 0).await
}
