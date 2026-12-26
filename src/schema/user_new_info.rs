use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::Bytes;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserNewInfo {
        pub avatar: Bytes => Avatar bson: "avatar";
        pub avatar_nano_ts: NanoTS => AvatarNanoTS bson: "avatar_nano_ts";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
    }
}

pub async fn get_user_new_info(user_id: &UUserID) -> Result<Option<UserNewInfo>> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    let fields = get_fields::<User, UserNewInfo>();
    none_if_no_documents(USER_C.get().find_one(&query, Some(&fields)).await)
}
