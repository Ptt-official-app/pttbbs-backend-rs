use super::CollectionSlot;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

pub static ACCESS_TOKEN_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AccessToken {
        pub access_token: String => AccessToken bson: "access_token";
        pub user_id: UUserID => UserID bson: "user_id";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

pub const ACCESS_TOKEN_ACCESS_TOKEN_B: &str = "access_token";
pub const ACCESS_TOKEN_USER_ID_B: &str = "user_id";
pub const ACCESS_TOKEN_UPDATE_NANO_TS_B: &str = "update_nano_ts";

impl AccessToken {
    pub fn new(user_id: UUserID, jwt: String, now_nano_ts: NanoTS) -> Self {
        AccessToken {
            access_token: jwt,
            user_id,
            update_nano_ts: now_nano_ts,
        }
    }
}

pub async fn update_access_token(access_token: &AccessToken) -> Result<()> {
    let query = bson_m! {
        ACCESS_TOKEN_USER_ID_B => access_token.user_id,
        ACCESS_TOKEN_ACCESS_TOKEN_B => access_token.access_token,
    };
    ACCESS_TOKEN_C.get().update(&query, access_token).await?;
    Ok(())
}
