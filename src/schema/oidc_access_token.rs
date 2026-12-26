use super::utils::{from_json_text, not_found_if, one_second_longer, to_json_text};
use super::{
    ERR_NOT_FOUND, RDB_PREFIX_OIDC_OP_ACCESS_TOKEN,
    RDB_PREFIX_OIDC_OP_ACCESS_TOKEN_SUBJECT_CLIENTID, RDB_PREFIX_SEPARATOR, rdb,
};
use crate::db::{ERR_REDIS_NIL, rdb_del, rdb_get, rdb_sadd, rdb_set_nx, rdb_smembers, rdb_srem};
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::{Slice, Time};
use crate::types::ACCESS_TOKEN_EXPIRE_TS_DURATION;

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OIDCAccessToken {
        pub id: String => ID json: "id" bson: "id";
        pub application_id: String => ApplicationID json: "appid" bson: "appid";
        pub subject: String => Subject json: "sub" bson: "sub";
        pub refresh_token_id: String => RefreshTokenID json: "refresh" bson: "refresh";
        pub audience: Slice<String> => Audience json: "aud" bson: "aud";
        pub expiration: Time => Expiration json: "exp" bson: "exp";
        pub scopes: Slice<String> => Scopes json: "scopes" bson: "scopes";
    }
}

/// The set of a subject and client can hold the ids of tokens that have expired; they are skipped.
pub async fn get_oidc_access_tokens_by_subject_and_client_id(
    subject: &str,
    client_id: &str,
) -> Result<Vec<OIDCAccessToken>> {
    let ids = rdb_smembers(rdb(), &subject_client_id_key(subject, client_id)).await?;
    let mut access_tokens = Vec::with_capacity(ids.len());
    for id in &ids {
        match get_oidc_access_token(id).await {
            Err(e) if e == ERR_NOT_FOUND => {}
            found => access_tokens.extend(found?),
        }
    }
    Ok(access_tokens)
}

/// `None` if the stored value is JSON `null`.
///
/// Err: `ERR_NOT_FOUND`
pub async fn get_oidc_access_token(access_token_id: &str) -> Result<Option<OIDCAccessToken>> {
    let value = rdb_get(rdb(), &access_token_key(access_token_id)).await;
    from_json_text(&value.map_err(not_found_if(ERR_REDIS_NIL))?)
}

pub async fn set_oidc_access_token(access_token: &OIDCAccessToken) -> Result<()> {
    // Not reported, as in Go. It only happens with an expiration after the year 9999.
    let Ok(value) = to_json_text(access_token) else {
        return Ok(());
    };
    let expire = ACCESS_TOKEN_EXPIRE_TS_DURATION.get();
    let set_key = subject_client_id_key(&access_token.subject, &access_token.application_id);
    rdb_sadd(rdb(), &set_key, &access_token.id, one_second_longer(expire)).await?;
    rdb_set_nx(rdb(), &access_token_key(&access_token.id), &value, expire).await
}

/// It is no error when the token has expired or was deleted.
pub async fn delete_oidc_access_token(access_token_id: &str) -> Result<()> {
    let access_token = match get_oidc_access_token(access_token_id).await {
        Err(e) if e == ERR_NOT_FOUND => return Ok(()),
        found => found?,
    };
    let Some(access_token) = access_token else {
        panic!("the access token {access_token_id:?} is stored as null");
    };
    rdb_del(rdb(), &access_token_key(&access_token.id)).await?;
    let set_key = subject_client_id_key(&access_token.subject, &access_token.application_id);
    rdb_srem(rdb(), &set_key, access_token_id).await
}

fn access_token_key(access_token_id: &str) -> String {
    format!("{RDB_PREFIX_OIDC_OP_ACCESS_TOKEN}{access_token_id}")
}

fn subject_client_id_key(subject: &str, client_id: &str) -> String {
    format!(
        "{RDB_PREFIX_OIDC_OP_ACCESS_TOKEN_SUBJECT_CLIENTID}{subject}{RDB_PREFIX_SEPARATOR}{client_id}"
    )
}
