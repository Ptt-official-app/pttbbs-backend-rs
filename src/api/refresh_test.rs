use super::testinit::{
    TestRequest, deserialize_user_detail_and_update_db_for_test, setup_test, store_web_client,
    use_provider,
};
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{NanoTS, WEB_CLIENT_ID};

#[test]
fn test_refresh() {
    let _t = go_test!("TestRefresh");
    let _state = setup_test();
    let _provider = use_provider();
    let refresh_with = async |client_id: &str, refresh_token: &str| {
        let user = UserInfo {
            user_id: guest_id(),
            is_over18: true,
            ..Default::default()
        };
        let params = RefreshParams {
            client_id: client_id.into(),
            refresh_token: refresh_token.into(),
            ..Default::default()
        };
        let context = TestRequest::post(REFRESH_R, &NoParams::default()).context();
        refresh("localhost", &user, &params, &context).await
    };
    let invalid_token = || Err(Failure::new(401, ERR_INVALID_TOKEN));
    block_on(async {
        let user = api_var("testUserSYSOP_b");
        let update_nano_ts = NanoTS(123456890000000000);
        deserialize_user_detail_and_update_db_for_test(&user, update_nano_ts).await;
        store_web_client().await;
        let tokens = gen_access_and_refresh_tokens("SYSOP", WEB_CLIENT_ID, "").await;
        let refresh_token = tokens.unwrap().refresh_token;
        assert_ne!(refresh_token, "");

        // wrong client.
        let result = refresh_with("other-client", &refresh_token).await;
        assert_eq!(result, invalid_token());

        // empty refresh token.
        let result = refresh_with("", "").await;
        assert_eq!(result, Err(Failure::new(400, ERR_INVALID_PARAMS)));

        // refresh.
        let result = refresh_with(WEB_CLIENT_ID, &refresh_token).await.unwrap();
        assert_eq!(result.username, "SYSOP");
        assert_eq!(result.token_type, "bearer");
        assert_ne!(result.refresh_token, "");
        assert_ne!(result.refresh_token, refresh_token);
        assert_ne!(result.access_expire_ts, 0);
        assert_eq!(result.refresh_expire_ts, 86400);
        let verified = verify_access_token(&result.access_token).await.unwrap();
        assert_eq!(verified.user_id, "SYSOP");

        // the old refresh token is rotated out.
        assert_eq!(refresh_with("", &refresh_token).await, invalid_token());

        // the new refresh token works.
        assert!(refresh_with("", &result.refresh_token).await.is_ok());
    });
}
