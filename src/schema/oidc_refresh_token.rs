use super::utils::{from_json_text, not_found_if, to_json_text};
use super::{ERR_NOT_FOUND, RDB_PREFIX_OIDC_OP_REFRESH_TOKEN, rdb};
use crate::db::{ERR_REDIS_NIL, rdb_del, rdb_del_existing, rdb_get, rdb_set};
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::{Slice, Time};
use crate::types::REFRESH_TOKEN_EXPIRE_TS_DURATION;

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OIDCRefreshToken {
        pub id: String => ID json: "id" bson: "id";
        pub token: String => Token json: "token" bson: "token";
        pub auth_time: Time => AuthTime json: "auth_time" bson: "auth_time";
        pub amr: Slice<String> => AMR json: "amr" bson: "amr";
        pub audience: Slice<String> => Audience json: "aud" bson: "aud";
        pub subject: String => Subject json: "sub" bson: "sub";
        pub application_id: String => ApplicationID json: "appid" bson: "appid";
        pub expiration: Time => Expiration json: "exp" bson: "exp";
        pub scopes: Slice<String> => Scopes json: "scope" bson: "scope";
        pub access_token: String => AccessToken json: "access" bson: "access";
    }
}

/// Err: `ERR_NOT_FOUND`
pub async fn get_oidc_refresh_token(refresh_token_id: &str) -> Result<OIDCRefreshToken> {
    let value = rdb_get(rdb(), &refresh_token_key(refresh_token_id)).await;
    let value = value.map_err(not_found_if(ERR_REDIS_NIL))?;
    if value.is_empty() {
        return Err(ERR_NOT_FOUND);
    }
    from_json_text(&value)
}

/// Returns the refresh token and deletes it, so that a refresh token can be rotated only once.
/// Concurrent consumers of the same token get `ERR_NOT_FOUND` except for one.
pub async fn consume_oidc_refresh_token(refresh_token_id: &str) -> Result<OIDCRefreshToken> {
    let refresh_token = get_oidc_refresh_token(refresh_token_id).await?;
    if !rdb_del_existing(rdb(), &refresh_token_key(refresh_token_id)).await? {
        return Err(ERR_NOT_FOUND);
    }
    Ok(refresh_token)
}

pub async fn set_oidc_refresh_token(refresh_token: &OIDCRefreshToken) -> Result<()> {
    let value = to_json_text(refresh_token)?;
    let expire = REFRESH_TOKEN_EXPIRE_TS_DURATION.get();
    rdb_set(rdb(), &refresh_token_key(&refresh_token.id), &value, expire).await
}

pub async fn delete_oidc_refresh_token(refresh_token_id: &str) -> Result<()> {
    rdb_del(rdb(), &refresh_token_key(refresh_token_id)).await
}

fn refresh_token_key(refresh_token_id: &str) -> String {
    format!("{RDB_PREFIX_OIDC_OP_REFRESH_TOKEN}{refresh_token_id}")
}
