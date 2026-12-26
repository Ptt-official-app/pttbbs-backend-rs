use super::testinit::{
    TestRequest, deserialize_user_detail_and_update_db_for_test, setup_test, store_web_client,
    use_provider,
};
use super::*;
use crate::go_test;
use crate::schema::{
    OIDCRefreshToken, delete_oidc_access_token, get_oidc_access_token, get_oidc_refresh_token,
    set_oidc_access_token, set_oidc_refresh_token,
};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{NanoTS, REFRESH_TOKEN_NAME, WEB_CLIENT_ID};

fn guest() -> UserInfo {
    UserInfo {
        user_id: guest_id(),
        is_over18: true,
        ..Default::default()
    }
}

/// The access token of a login, and a refresh token bound to it in the token store.
async fn gen_tokens_with_refresh_token() -> (String, String) {
    let tokens = gen_access_and_refresh_tokens("SYSOP", WEB_CLIENT_ID, "");
    let access_token = tokens.await.unwrap().access_token;
    let claims = login_register_utils::parse_access_token(&access_token);
    let token_id = claims.await.unwrap().jwt_id;
    let mut stored = get_oidc_access_token(&token_id).await.unwrap().unwrap();

    let refresh_token = "test-refresh-token".to_string();
    stored.refresh_token_id = refresh_token.clone();
    delete_oidc_access_token(&token_id).await.unwrap();
    set_oidc_access_token(&stored).await.unwrap();
    set_oidc_refresh_token(&OIDCRefreshToken {
        id: refresh_token.clone(),
        token: refresh_token.clone(),
        application_id: WEB_CLIENT_ID.into(),
        subject: "SYSOP".into(),
        access_token: token_id,
        ..Default::default()
    })
    .await
    .unwrap();
    (access_token, refresh_token)
}

async fn store_sysop() {
    let user = api_var("testUserSYSOP_b");
    let update_nano_ts = NanoTS(123456890000000000);
    deserialize_user_detail_and_update_db_for_test(&user, update_nano_ts).await;
}

async fn assert_revoked(access_token: &str, refresh_token: &str) {
    let verified = verify_access_token(access_token).await;
    assert_eq!(verified.err(), Some(ERR_INVALID_TOKEN));
    assert!(get_oidc_refresh_token(refresh_token).await.is_err());
}

#[test]
fn test_logout() {
    let t = go_test!("TestLogout");
    let _state = setup_test();
    let context = TestRequest::post(LOGOUT_R, &NoParams::default()).context();
    t.run_async("", async {
        let result = logout("localhost", &guest(), &NoParams::default(), &context).await;
        assert_eq!(result, Ok(()));
    });
}

#[test]
fn test_logout_revokes_token() {
    let _t = go_test!("TestLogoutRevokesToken");
    let _state = setup_test();
    let _provider = use_provider();
    block_on(async {
        store_sysop().await;
        store_web_client().await;
        let (access_token, refresh_token) = gen_tokens_with_refresh_token().await;
        let verified = verify_access_token(&access_token).await.unwrap();
        assert_eq!(verified.user_id, "SYSOP");

        let request = TestRequest::post(LOGOUT_R, &NoParams::default());
        let request = request.header("Authorization", &format!("Bearer {access_token}"));
        let result = logout(
            "localhost",
            &guest(),
            &NoParams::default(),
            &request.context(),
        )
        .await;
        assert_eq!(result, Ok(()));

        assert_revoked(&access_token, &refresh_token).await;
    });
}

#[test]
fn test_logout_revokes_refresh_token_from_cookie() {
    let _t = go_test!("TestLogoutRevokesRefreshTokenFromCookie");
    let _state = setup_test();
    let _provider = use_provider();
    block_on(async {
        store_sysop().await;
        store_web_client().await;
        let (access_token, refresh_token) = gen_tokens_with_refresh_token().await;

        // only the refresh token is sent (e.g. the access token cookie already expired).
        let request = TestRequest::post(LOGOUT_R, &NoParams::default());
        let cookie = format!("{}={refresh_token}", REFRESH_TOKEN_NAME.get());
        let context = request.header("Cookie", &cookie).context();
        let result = logout("localhost", &guest(), &NoParams::default(), &context).await;
        assert_eq!(result, Ok(()));

        assert_revoked(&access_token, &refresh_token).await;
    });
}
