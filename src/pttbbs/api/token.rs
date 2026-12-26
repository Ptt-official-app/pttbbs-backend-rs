use super::config_vars::{EMAIL_JWT_SECRET, JWT_TOKEN_EXPIRE_TS};
use crate::gocompat::error::{Error, Result};
use crate::gocompat::jwt::{parse_hmac, sign_hs256};
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::types::now_ts;
use crate::{go_newtype, go_string_type, go_struct};

pub const ERR_INVALID_TOKEN: Error = Error::new("invalid token");

go_newtype! {
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct EmailTokenContext(pub String);
}

pub const CONTEXT_CHANGE_EMAIL: &str = "email";
pub const CONTEXT_SET_ID_EMAIL: &str = "id_email";

go_string_type!(EmailTokenContext);

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EmailJwtClaim {
        pub client_info: String => ClientInfo json:"cli";
        pub context: String => Context json:"ctx";
        pub email: String => Email json:"eml";
        pub expire: isize => Expire json:"exp";
        pub uuser_id: String => UUserID json:"sub";
    }
}

/// go-pttbbs expires this token after `JWT_TOKEN_EXPIRE_TS`, not `EMAIL_JWT_TOKEN_EXPIRE_TS`.
pub fn create_email_token(
    user_id: &UUserID,
    client_info: &str,
    email: &str,
    context: &str,
) -> Result<String> {
    let claims = EmailJwtClaim {
        client_info: client_info.to_string(),
        context: context.to_string(),
        email: email.to_string(),
        expire: now_ts().0 as isize + JWT_TOKEN_EXPIRE_TS.get(),
        uuser_id: user_id.0.clone(),
    };
    sign_hs256(&claims, &EMAIL_JWT_SECRET.get())
}

pub fn verify_email_jwt(raw: &str, context: &str) -> Result<EmailJwtClaim> {
    let claims = parse_hmac(raw, &EMAIL_JWT_SECRET.get()).map_err(|_| ERR_INVALID_TOKEN)?;
    let text = |name: &str| match claims.get(name) {
        None => Ok(String::new()),
        Some(serde_json::Value::String(value)) => Ok(value.clone()),
        Some(_) => Err(ERR_INVALID_TOKEN),
    };
    let claim = EmailJwtClaim {
        client_info: text("cli")?,
        context: text("ctx")?,
        email: text("eml")?,
        expire: match claims.get("exp") {
            None => 0,
            Some(value) => value.as_f64().ok_or(ERR_INVALID_TOKEN)? as isize,
        },
        uuser_id: text("sub")?,
    };
    if now_ts().0 as isize > claim.expire || claim.context != context {
        return Err(ERR_INVALID_TOKEN);
    }
    Ok(claim)
}
