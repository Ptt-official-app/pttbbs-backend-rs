use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserNameInfo {
        pub username: String => Username bson: "username";
        pub nickname: String => Nickname bson: "nickname";
    }
}

pub async fn get_user_name_info(user_id: &UUserID) -> Result<Option<UserNameInfo>> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    let fields = get_fields::<User, UserNameInfo>();
    none_if_no_documents(USER_C.get().find_one(&query, Some(&fields)).await)
}
