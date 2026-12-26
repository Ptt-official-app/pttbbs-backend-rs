use super::op::Storage as _;
use super::op::storage::{JsonWebKey, StorageError};
use super::testinit::{setup_test, storage};
use crate::gocompat::Bytes;
use crate::schema::{ERR_NOT_FOUND, OIDC_KEY_C, OIDC_KEY_CLIENT_ID_B, OIDC_KEY_KEY_ID_B, OIDCKey};
use crate::testutil::block_on;
use crate::{bson_m, go_test};

#[test]
fn test_storage_get_key_by_id_and_client_id() {
    let t = go_test!("TestStorage_GetKeyByIDAndClientID");
    let _state = setup_test();

    let s = storage();

    let pub_key = ed25519_dalek::SigningKey::from_bytes(&[5; 32])
        .verifying_key()
        .to_bytes();
    let key = OIDCKey {
        client_id: "client_id".to_string(),
        key_id: "key_id".to_string(),
        key: Some(Bytes::from(&pub_key)),
    };
    let query = bson_m! {
        OIDC_KEY_CLIENT_ID_B => key.client_id,
        OIDC_KEY_KEY_ID_B => key.key_id,
    };
    block_on(OIDC_KEY_C.get().create_only(&query, &key)).unwrap();

    t.run_async("unknown key", async {
        let got = s
            .get_key_by_id_and_client_id("unknown_key_id", "client_id")
            .await;
        assert_eq!(got.unwrap_err(), StorageError::Other(ERR_NOT_FOUND));
    });

    t.run_async("known key", async {
        let got = s.get_key_by_id_and_client_id("key_id", "client_id").await;
        let want = JsonWebKey {
            key_id: "key_id".to_string(),
            key: pub_key.to_vec(),
        };
        assert_eq!(got.unwrap(), want);
    });
}
