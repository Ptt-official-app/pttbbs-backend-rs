use super::testinit::setup_test;
use super::*;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_test};

#[test]
fn test_update_access_token() {
    let t = go_test!("TestUpdateAccessToken");
    let _state = setup_test();

    let user_id = UUserID::from("SYSOP");
    let access_token = AccessToken::new(
        user_id.clone(),
        "test_jwt".to_string(),
        NanoTS(1234567890000000000),
    );

    t.run_async("", async {
        update_access_token(&access_token).await.unwrap();

        let query = bson_m! { ACCESS_TOKEN_USER_ID_B => user_id };
        let got: AccessToken = ACCESS_TOKEN_C.get().find_one(&query, None).await.unwrap();

        let expected = AccessToken {
            access_token: "test_jwt".to_string(),
            user_id,
            update_nano_ts: got.update_nano_ts,
        };
        assert_eq!(got, expected);
    });
}
