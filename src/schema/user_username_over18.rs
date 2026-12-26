use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserUsernameOver18 {
        pub user_id: UUserID => UserID bson: "user_id";
        pub username: String => Username bson: "username";
        pub over18: bool => Over18 bson: "over18";
    }
}

pub async fn get_user_username_over18_by_username(
    username: &str,
) -> Result<Option<UserUsernameOver18>> {
    let query = bson_m! { USER_USERNAME_B => username.to_string() };
    let fields = get_fields::<User, UserUsernameOver18>();
    none_if_no_documents(USER_C.get().find_one(&query, Some(&fields)).await)
}
