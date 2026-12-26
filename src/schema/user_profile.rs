use super::*;
use crate::gocompat::error::Result;
use crate::oidc::language::Tag;
use crate::pttbbs::bbs::UUserID;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserProfile {
        pub user_id: UUserID => UserID bson: "user_id";
        pub username: String => Username bson: "username";

        pub family_name: String => FamilyName bson: "familyname";
        pub given_name: String => GivenName bson: "givenname";
        pub locale: Tag => Locale bson: "locale";
    }
}

pub async fn get_user_profile(user_id: &UUserID) -> Result<UserProfile> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    USER_C.get().find_one(&query, None).await
}
