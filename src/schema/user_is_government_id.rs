use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserIsGovernmentID {
        pub user_id: UUserID => UserID bson: "user_id";

        pub is_government_id: bool => IsGovernmentID bson: "is_government_id";
        pub is_government_id_ns: NanoTS => IsGovernmentIDNS bson: "is_government_id_ns";
    }
}

pub async fn update_user_is_government_id(
    user_id: &UUserID,
    is_government_id: bool,
    update_ns: NanoTS,
) -> Result<()> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    let user_is_government_id = UserIsGovernmentID {
        user_id: user_id.clone(),
        is_government_id,
        is_government_id_ns: update_ns,
    };
    let user_c = USER_C.get();
    user_c
        .update_one_only(&query, &user_is_government_id)
        .await?;
    Ok(())
}
