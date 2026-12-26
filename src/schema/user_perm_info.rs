use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::api::GUEST;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::PERM;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserPermInfo {
        pub user_id: UUserID => UserID bson: "user_id";

        pub userlevel: PERM => Userlevel bson: "perm";

        pub over18: bool => Over18 bson: "over18";

        pub numlogindays: isize => Numlogindays bson: "login_days";

        /// 評價為壞文章數
        pub bad_post: isize => BadPost bson: "bad_post";

        pub cooldown_nano_ts: NanoTS => CooldownNanoTS bson: "cooldown_nano_ts";
        pub posttime: isize => Posttime bson: "postitme";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

pub async fn get_user_perm_info(user_id: &UUserID) -> Result<Option<UserPermInfo>> {
    // XXX for guest
    if user_id.0 == GUEST.get() {
        return Ok(Some(UserPermInfo {
            user_id: user_id.clone(),
            over18: true,
            ..Default::default()
        }));
    }

    let query = bson_m! { USER_USER_ID_B => *user_id };
    let fields = get_fields::<User, UserPermInfo>();
    none_if_no_documents(USER_C.get().find_one(&query, Some(&fields)).await)
}
