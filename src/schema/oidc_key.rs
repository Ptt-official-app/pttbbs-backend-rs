use super::CollectionSlot;
use super::utils::not_found_if;
use crate::db::ERR_NO_DOCUMENTS;
use crate::gocompat::Bytes;
use crate::gocompat::error::Result;
use crate::{bson_m, go_struct};

pub static OIDC_KEY_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    /// For client-id with the possibility of multiple keys.
    /// A very typical scenario is to transition the expiring keys.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OIDCKey {
        pub client_id: String => ClientID json: "client_id" bson: "client_id";
        pub key_id: String => KeyID json: "key_id" bson: "key_id";
        /// An Ed25519 public key. The length is not checked.
        pub key: Option<Bytes> => Key json: "key" bson: "key";
    }
}

pub const OIDC_KEY_CLIENT_ID_B: &str = "client_id";
pub const OIDC_KEY_KEY_ID_B: &str = "key_id";
pub const OIDC_KEY_KEY_B: &str = "key";

/// Err: `ERR_NOT_FOUND`
pub async fn get_oidc_key(client_id: &str, key_id: &str) -> Result<OIDCKey> {
    let query = bson_m! {
        OIDC_KEY_CLIENT_ID_B => client_id.to_string(),
        OIDC_KEY_KEY_ID_B => key_id.to_string(),
    };
    let found = OIDC_KEY_C.get().find_one(&query, None).await;
    found.map_err(not_found_if(ERR_NO_DOCUMENTS))
}
