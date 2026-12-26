use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

pub static USER_EMAIL_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserEmail {
        pub user_id: UUserID => UserID bson: "user_id";
        pub email: String => Email bson: "email";

        pub is_default: bool => IsDefault bson: "is_default,omitempty";

        pub create_nano_ts: NanoTS => CreateNanoTS bson: "create_nano_ts";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

pub const USER_EMAIL_USER_ID_B: &str = "user_id";
pub const USER_EMAIL_EMAIL_B: &str = "email";
pub const USER_EMAIL_IS_DEFAULT_B: &str = "is_default";
pub const USER_EMAIL_CREATE_NANO_TS_B: &str = "create_nano_ts";
pub const USER_EMAIL_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub async fn get_user_email_by_user_id(user_id: &UUserID) -> Result<Option<UserEmail>> {
    let query = bson_m! { USER_EMAIL_USER_ID_B => *user_id };
    none_if_no_documents(USER_EMAIL_C.get().find_one(&query, None).await)
}

pub async fn get_user_email_by_email(email: &str) -> Result<Option<UserEmail>> {
    let query = bson_m! { USER_EMAIL_EMAIL_B => email.to_string() };
    none_if_no_documents(USER_EMAIL_C.get().find_one(&query, None).await)
}

/// Err: `ERR_NO_CREATE` if the e-mail address is taken.
pub async fn create_user_email(
    user_id: &UUserID,
    email: &str,
    is_default: bool,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! { USER_EMAIL_EMAIL_B => email.to_string() };
    let user_email = UserEmail {
        user_id: user_id.clone(),
        email: email.to_string(),
        is_default,
        create_nano_ts: update_nano_ts,
        update_nano_ts,
    };
    let ret = USER_EMAIL_C.get().create_only(&query, &user_email).await?;
    if ret.upserted_count != 1 {
        return Err(ERR_NO_CREATE);
    }
    Ok(())
}

/// Err: `ERR_NO_MATCH` if the user does not have the e-mail address, or the record is not older.
pub async fn update_user_email_is_default(
    user_id: &UUserID,
    email: &str,
    is_default: bool,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! {
        USER_EMAIL_USER_ID_B => *user_id,
        USER_EMAIL_EMAIL_B => email.to_string(),
        USER_EMAIL_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
    };
    let to_update = bson_m! {
        USER_EMAIL_IS_DEFAULT_B => is_default,
        USER_EMAIL_UPDATE_NANO_TS_B => update_nano_ts,
    };
    let r = USER_EMAIL_C
        .get()
        .update_one_only(&query, &to_update)
        .await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
