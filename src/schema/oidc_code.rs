use super::utils::not_found_if;
use super::{ERR_NOT_FOUND, RDB_PREFIX_OIDC_OP_CHALLENGE, rdb};
use crate::db::{ERR_REDIS_NIL, rdb_del_existing, rdb_get, rdb_set_nx};
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::types::EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION;

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OIDCCode {
        pub code: String => Code bson: "code";
        pub request_id: String => RequestID bson: "req";
    }
}

pub async fn save_oidc_code(request_id: &str, code: &str) -> Result<()> {
    let expire = EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION.get();
    rdb_set_nx(rdb(), &code_key(code), request_id, expire).await
}

/// Returns the request-id of the code and deletes the code, so that a code can be exchanged only
/// once. Concurrent exchanges of the same code get `ERR_NOT_FOUND` except for one.
pub async fn consume_oidc_code(code: &str) -> Result<String> {
    let request_id = rdb_get(rdb(), &code_key(code)).await;
    let request_id = request_id.map_err(not_found_if(ERR_REDIS_NIL))?;
    if !rdb_del_existing(rdb(), &code_key(code)).await? {
        return Err(ERR_NOT_FOUND);
    }
    Ok(request_id)
}

fn code_key(code: &str) -> String {
    format!("{RDB_PREFIX_OIDC_OP_CHALLENGE}{code}")
}
