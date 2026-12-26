use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::types::{CLIENT_TYPE_APP, CLIENT_TYPE_WEB, NanoTS};

#[test]
fn test_update_client() {
    let t = go_test!("TestUpdateClient");
    let _state = setup_test();

    let client = Client::new(
        "test_client_id2".to_string(),
        CLIENT_TYPE_APP.into(),
        Slice::default(),
        "localhost".to_string(),
    );
    for expected in [Ok(()), Err(ERR_NO_MATCH)] {
        t.run_async("", async {
            assert_eq!(update_client(&client).await, expected);
            assert_eq!(get_client("test_client_id2").await.unwrap(), client);
        });
    }
}

#[test]
fn test_create_client() {
    let t = go_test!("TestCreateClient");
    let _state = setup_test();

    let new_client = |redirect_uri: &str| {
        Client::new(
            "test_client_id3".to_string(),
            CLIENT_TYPE_WEB.into(),
            vec![redirect_uri.to_string()].into(),
            "localhost".to_string(),
        )
    };
    let client = new_client("https://good.example/cb");
    let mut hijack = new_client("https://evil.example/cb");
    hijack.update_nano_ts = NanoTS(client.update_nano_ts.0 + 1);

    let cases = [
        ("create", &client, Ok(())),
        (
            "existing client id is rejected and untouched",
            &hijack,
            Err(ERR_CLIENT_ALREADY_EXISTS),
        ),
    ];
    for (name, c, expected) in cases {
        t.run_async(name, async {
            assert_eq!(create_client(c).await, expected);
            assert_eq!(get_client("test_client_id3").await.unwrap(), client);
        });
    }
}

#[test]
fn an_unknown_client_is_not_found() {
    let _state = setup_test();
    crate::testutil::block_on(async {
        assert_eq!(get_client("unknown").await, Err(ERR_NOT_FOUND));
        assert_eq!(get_oidc_key("unknown", "unknown").await, Err(ERR_NOT_FOUND));
    });
}
