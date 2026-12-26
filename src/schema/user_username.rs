use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserUsername {
        pub user_id: UUserID => UserID bson: "user_id";
        pub username: String => Username bson: "username";
        pub username_ns: NanoTS => UsernameNS bson: "username_ns";
    }
}

/// A user that exists keeps the name.
pub async fn create_username(user_id: &UUserID, username: &str, update_ns: NanoTS) -> Result<()> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    let user_username = UserUsername {
        user_id: user_id.clone(),
        username: username.to_string(),
        username_ns: update_ns,
    };
    USER_C.get().create_only(&query, &user_username).await?;
    Ok(())
}

pub async fn get_user_username_by_username(username: &str) -> Result<Option<UserUsername>> {
    let query = bson_m! { USER_USERNAME_B => username.to_string() };
    let fields = get_fields::<User, UserUsername>();
    none_if_no_documents(USER_C.get().find_one(&query, Some(&fields)).await)
}

pub async fn get_user_username_by_user_id(user_id: &UUserID) -> Result<Option<UserUsername>> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    let fields = get_fields::<User, UserUsername>();
    none_if_no_documents(USER_C.get().find_one(&query, Some(&fields)).await)
}
