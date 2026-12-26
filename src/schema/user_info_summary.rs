use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserInfoSummary {
        pub user_id: UUserID => UserID bson: "user_id";
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

pub async fn get_user_info_summary(user_id: &UUserID) -> Result<Option<UserInfoSummary>> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    let fields = get_fields::<User, UserInfoSummary>();
    none_if_no_documents(USER_C.get().find_one(&query, Some(&fields)).await)
}
