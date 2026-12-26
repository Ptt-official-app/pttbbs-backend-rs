use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserIsGovernmentIDOver18 {
        pub user_id: UUserID => UserID bson: "user_id";

        pub is_government_id: bool => IsGovernmentID bson: "is_government_id";
        pub is_government_id_ns: NanoTS => IsGovernmentIDNS bson: "is_government_id_ns";
        pub over18: bool => Over18 bson: "over18";
    }
}

pub async fn set_user_is_government_id_over18(user_id: &UUserID, update_ns: NanoTS) -> Result<()> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    let user_is_government_id_over18 = UserIsGovernmentIDOver18 {
        user_id: user_id.clone(),
        is_government_id: true,
        is_government_id_ns: update_ns,
        over18: true,
    };
    let user_c = USER_C.get();
    user_c
        .update_one_only(&query, &user_is_government_id_over18)
        .await?;
    Ok(())
}
