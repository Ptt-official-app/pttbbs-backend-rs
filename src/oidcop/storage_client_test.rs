use super::op::Storage as _;
use super::op::storage::{Client as _, StorageError};
use super::testinit::{setup_test, storage};
use crate::go_test;
use crate::gocompat::Slice;
use crate::schema::{self, Client, ERR_NOT_FOUND};
use crate::testutil::block_on;
use crate::types::CLIENT_TYPE_APP;

const NOT_FOUND: StorageError = StorageError::Other(ERR_NOT_FOUND);

#[test]
fn test_storage_unknown_client() {
    let t = go_test!("TestStorage_UnknownClient");
    let _state = setup_test();

    let s = storage();

    let known = Client::new(
        "known_client_id".to_string(),
        CLIENT_TYPE_APP.into(),
        Slice::default(),
        "localhost".to_string(),
    );
    block_on(schema::update_client(&known)).unwrap();

    t.run_async("GetClientByClientID unknown", async {
        let client = s.get_client_by_client_id("unknown_client_id").await;
        assert_eq!(client.unwrap_err(), NOT_FOUND);
    });

    t.run_async("GetClientByClientID known", async {
        let client = s.get_client_by_client_id("known_client_id").await.unwrap();
        assert_eq!(client.id(), "known_client_id");
    });

    t.run_async("ClientCredentials unknown", async {
        let client = s.client_credentials("unknown_client_id", "secret").await;
        assert_eq!(client.unwrap_err(), NOT_FOUND);
    });

    t.run_async("ClientCredentialsTokenRequest unknown", async {
        let request = s
            .client_credentials_token_request("unknown_client_id", Slice::default())
            .await;
        assert_eq!(request.unwrap_err(), NOT_FOUND);
    });

    t.run_async("AuthorizeClientIDSecret unknown", async {
        let result = s
            .authorize_client_id_secret("unknown_client_id", "secret")
            .await;
        assert_eq!(result.unwrap_err(), NOT_FOUND);
    });
}
