use super::utils::to_json_text;
use super::{EMAIL_VERIFICATION_TOKEN_LEN, RDB_PREFIX_EMAIL, rdb};
use crate::db::{rdb_get, rdb_set_nx};
use crate::go_struct;
use crate::gocompat::Duration;
use crate::gocompat::base64::Encoding;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::json;

go_struct! {
    /// The value stored under the verification token.
    ///
    /// The stored format is the base64 of the JSON. Entries written before the
    /// salt was removed still carry a "Salt" field, which is ignored when reading.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EmailVerification {
        pub email: String => Email;
    }
}

/// Stores email under a random token and returns the token.
///
/// The token is the only secret: it is 32 random bytes, so the Redis key can not be guessed.
pub async fn set_email_verification(email: &str, expire_ts_duration: Duration) -> Result<String> {
    // A cryptographically secure generator that the operating system seeds.
    let token_bytes: [u8; EMAIL_VERIFICATION_TOKEN_LEN] = rand::random();
    let token = Encoding::RawUrl.encode(&token_bytes);

    let email_verification = serialize_email_verification(email)?;
    let key = format!("{RDB_PREFIX_EMAIL}{token}");
    rdb_set_nx(rdb(), &key, &email_verification, expire_ts_duration).await?;
    Ok(token)
}

fn serialize_email_verification(email: &str) -> Result<String> {
    let email_verification = to_json_text(&EmailVerification {
        email: email.to_string(),
    })?;
    Ok(Encoding::Url.encode(email_verification.as_bytes()))
}

fn deserialize_email_verification(email_verification: &str) -> Result<EmailVerification> {
    let text = Encoding::Url
        .decode(email_verification.as_bytes())
        .map_err(Error::from_display)?;
    let mut email_verification = EmailVerification::default();
    json::from_slice(&text, &mut email_verification).map_err(Error::from_display)?;
    Ok(email_verification)
}

pub async fn get_email_verification(token: &str) -> Result<EmailVerification> {
    let email_verification = rdb_get(rdb(), &format!("{RDB_PREFIX_EMAIL}{token}")).await?;
    deserialize_email_verification(&email_verification)
}
