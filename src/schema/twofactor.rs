use super::utils::{from_json_text, to_json_text};
use super::{RDB_PREFIX_2FA, RDB_PREFIX_2FA_ATTEMPT, rdb};
use crate::db::{rdb_del, rdb_get, rdb_incr_with_expire, rdb_set};
use crate::go_struct;
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TwoFactor {
        pub token: String => Token json: "token" bson: "token";
    }
}

/// The e-mail address is not stored.
pub async fn set_2fa(
    user_id: &UUserID,
    _email: &str,
    token: &str,
    expire_ts_duration: Duration,
) -> Result<()> {
    let two_factor = to_json_text(&TwoFactor {
        token: token.to_string(),
    })?;
    let key = format!("{RDB_PREFIX_2FA}{user_id}");
    rdb_set(rdb(), &key, &two_factor, expire_ts_duration).await
}

/// `None` if the stored value is JSON `null`.
pub async fn get_2fa(user_id: &UUserID) -> Result<Option<TwoFactor>> {
    let two_factor = rdb_get(rdb(), &format!("{RDB_PREFIX_2FA}{user_id}")).await?;
    from_json_text(&two_factor)
}

/// Increments the number of 2FA verification attempts of the user.
///
/// The counter expires expire_ts_duration after the first attempt.
/// It is intentionally not reset by [`set_2fa`], so requesting a new token
/// does not grant more attempts.
pub async fn incr_2fa_attempt(user_id: &UUserID, expire_ts_duration: Duration) -> Result<i64> {
    let key = format!("{RDB_PREFIX_2FA_ATTEMPT}{user_id}");
    rdb_incr_with_expire(rdb(), &key, expire_ts_duration).await
}

/// Removes the 2FA token of the user, so the token can not be used again.
pub async fn delete_2fa(user_id: &UUserID) -> Result<()> {
    rdb_del(rdb(), &format!("{RDB_PREFIX_2FA}{user_id}")).await
}

/// Removes the 2FA attempt counter of the user.
pub async fn reset_2fa_attempt(user_id: &UUserID) -> Result<()> {
    rdb_del(rdb(), &format!("{RDB_PREFIX_2FA_ATTEMPT}{user_id}")).await
}
