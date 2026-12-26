use super::utils::none_if_no_documents;
use super::*;
use crate::db::M;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::{
    EXPIRE_USER_ID_EMAIL_IS_NOT_SET_NANO_TS, EXPIRE_USER_ID_EMAIL_IS_SET_NANO_TS, NanoTS,
};
use crate::{bson_m, go_struct};

pub static USER_ID_EMAIL_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserIDEmail {
        pub user_id: UUserID => UserID bson: "user_id";
        pub id_email: String => IDEmail bson: "idemail";

        pub is_set: bool => IsSet bson: "is_set,omitempty";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

pub const USER_ID_EMAIL_USER_ID_B: &str = "user_id";
pub const USER_ID_EMAIL_ID_EMAIL_B: &str = "idemail";
pub const USER_ID_EMAIL_IS_SET_B: &str = "is_set";
pub const USER_ID_EMAIL_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub async fn get_user_id_email_by_user_id(
    user_id: &UUserID,
    update_nano_ts: NanoTS,
) -> Result<Option<UserIDEmail>> {
    let query = bson_m! { USER_ID_EMAIL_USER_ID_B => *user_id };
    get_user_id_email_core(&query, update_nano_ts).await
}

pub async fn get_user_id_email_by_email(
    email: &str,
    update_nano_ts: NanoTS,
) -> Result<Option<UserIDEmail>> {
    let query = bson_m! { USER_ID_EMAIL_ID_EMAIL_B => email.to_string() };
    get_user_id_email_core(&query, update_nano_ts).await
}

/// Removes a record that was not confirmed in time.
async fn get_user_id_email_core(query: &M, update_nano_ts: NanoTS) -> Result<Option<UserIDEmail>> {
    let user_id_email_c = USER_ID_EMAIL_C.get();
    let found = none_if_no_documents(user_id_email_c.find_one(query, None).await)?;
    let Some(user_id_email): Option<UserIDEmail> = found else {
        return Ok(None);
    };
    if user_id_email.is_set
        || !user_id_email.has_expired(
            update_nano_ts,
            EXPIRE_USER_ID_EMAIL_IS_NOT_SET_NANO_TS.get(),
        )
    {
        return Ok(Some(user_id_email));
    }

    user_id_email_c.remove(query).await?;
    Ok(None)
}

impl UserIDEmail {
    /// The difference of times that are far apart wraps, as in Go.
    fn has_expired(&self, now: NanoTS, lifetime: NanoTS) -> bool {
        now.0.wrapping_sub(self.update_nano_ts.0) >= lifetime.0
    }
}

/// Err: `ERR_NO_CREATE` if the user has a record that has not expired.
pub async fn create_user_id_email(
    user_id: &UUserID,
    email: &str,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! { USER_ID_EMAIL_USER_ID_B => *user_id };
    let user_id_email = UserIDEmail {
        user_id: user_id.clone(),
        id_email: email.to_string(),
        update_nano_ts,
        ..Default::default()
    };
    let user_id_email_c = USER_ID_EMAIL_C.get();
    let r = user_id_email_c.create_only(&query, &user_id_email).await?;
    if r.upserted_count > 0 {
        return Ok(());
    }

    let got: UserIDEmail = user_id_email_c.find_one(&query, None).await?;
    let is_set_lifetime = EXPIRE_USER_ID_EMAIL_IS_SET_NANO_TS.get();
    if got.is_set && !got.has_expired(update_nano_ts, is_set_lifetime) {
        return Err(ERR_NO_CREATE);
    }
    if !got.has_expired(
        update_nano_ts,
        EXPIRE_USER_ID_EMAIL_IS_NOT_SET_NANO_TS.get(),
    ) {
        return Err(ERR_NO_CREATE);
    }

    let older = query.with(
        USER_ID_EMAIL_UPDATE_NANO_TS_B,
        &bson_m! { "$lt" => update_nano_ts },
    );
    user_id_email_c
        .update_one_only(&older, &user_id_email)
        .await?;
    Ok(())
}

/// Err: `ERR_NO_MATCH` if the user does not have the e-mail address, or the record is not older.
pub async fn update_user_id_email_is_set(
    user_id: &UUserID,
    email: &str,
    is_set: bool,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! {
        USER_ID_EMAIL_USER_ID_B => *user_id,
        USER_ID_EMAIL_ID_EMAIL_B => email.to_string(),
        USER_ID_EMAIL_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
    };
    let to_update = bson_m! {
        USER_ID_EMAIL_IS_SET_B => is_set,
        USER_ID_EMAIL_UPDATE_NANO_TS_B => update_nano_ts,
    };
    let r = USER_ID_EMAIL_C
        .get()
        .update_one_only(&query, &to_update)
        .await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
