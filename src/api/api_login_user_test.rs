use axum::http::Method;

use super::testinit::{
    TestRequest, deserialize_user_detail_and_update_db_for_test, log_in, setup_test, use_provider,
};
use super::*;
use crate::go_test;
use crate::gocompat::error::Error;
use crate::oidcop::PROVIDER;
use crate::schema::{
    delete_oidc_access_token, get_oidc_access_token, get_oidc_refresh_token, set_oidc_access_token,
};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{
    ACCESS_TOKEN_NAME, CLIENT_TYPE_WEB, CSRF_TOKEN, NanoTS, PRODUCTION, SERVICE_MODE, WEB_CLIENT_ID,
};

/// The csrf-token is not checked everywhere.
struct Production;

impl Production {
    fn start() -> Self {
        SERVICE_MODE.set(PRODUCTION.into());
        Production
    }
}

impl Drop for Production {
    fn drop(&mut self) {
        SERVICE_MODE.reset();
    }
}

async fn store_sysop() {
    let user = api_var("testUserSYSOP_b");
    deserialize_user_detail_and_update_db_for_test(&user, NanoTS(123456890000000000)).await;
}

async fn log_in_sysop() -> String {
    store_sysop().await;
    log_in("SYSOP").await
}

#[test]
fn test_get_login_user() {
    let t = go_test!("Test_getLoginUser");
    let _state = setup_test();
    let _provider = use_provider();
    let _production = Production::start();

    let access_token = &*block_on(log_in_sysop());
    let csrf_token = &*create_csrf_token().unwrap();

    let guest = || Ok(guest_id());
    for (name, access_token, csrf_token, want) in [
        ("no token: guest", "", "", guest()),
        (
            "invalid token: 401",
            "invalid-token",
            csrf_token,
            Err(Failure::new(401, ERR_INVALID_TOKEN)),
        ),
        (
            "valid token without csrf-token: guest",
            access_token,
            "",
            guest(),
        ),
        (
            "valid token with csrf-token: user",
            access_token,
            csrf_token,
            Ok("SYSOP".into()),
        ),
    ] {
        t.run_async(name, async {
            let mut request = TestRequest::new(Method::GET, "/");
            if !access_token.is_empty() {
                let cookie = format!("{}={access_token}", ACCESS_TOKEN_NAME.get());
                request = request.header("Cookie", &cookie);
            }
            if !csrf_token.is_empty() {
                let cookie = format!("{}={csrf_token}", CSRF_TOKEN.get());
                request = request.header("Cookie", &cookie);
                request = request.header("X-CSRFToken", csrf_token);
            }
            let got = get_login_user(&request.context()).await;
            assert_eq!(got.map(|user| user.user_id), want);
        });
    }
}

#[test]
fn an_access_token_is_only_valid_while_it_is_stored_for_its_user() {
    let _state = setup_test();
    let provider = use_provider();
    block_on(async {
        let access_token = log_in_sysop().await;
        let token_id = PROVIDER.get().unwrap().verify_access_token(&access_token);
        let token_id = token_id.unwrap().jwt_id;

        let verified = verify_access_token(&access_token).await.unwrap();
        assert_eq!(verified.user_id, "SYSOP");
        assert_eq!(verified.client_id, WEB_CLIENT_ID);
        assert_eq!(verified.client_type, CLIENT_TYPE_WEB);
        assert!(verified.is_over18);

        let mut stored = get_oidc_access_token(&token_id).await.unwrap().unwrap();
        delete_oidc_access_token(&token_id).await.unwrap();
        let revoked = verify_access_token(&access_token).await;
        assert_eq!(revoked, Err(ERR_INVALID_TOKEN));

        stored.subject = "SYSOP2".to_string();
        set_oidc_access_token(&stored).await.unwrap();
        let of_another_user = verify_access_token(&access_token).await;
        assert_eq!(of_another_user, Err(ERR_INVALID_TOKEN));

        drop(provider);
        let recovered =
            "(recover) runtime error: invalid memory address or nil pointer dereference";
        let without_provider = verify_access_token(&access_token).await;
        assert_eq!(without_provider, Err(Error::new(recovered)));
    });
}

/// The ids of a new access token and its refresh token.
async fn new_token_ids() -> (String, String) {
    let access_token = log_in("SYSOP").await;
    let claims = PROVIDER.get().unwrap().verify_access_token(&access_token);
    let token_id = claims.unwrap().jwt_id;
    let stored = get_oidc_access_token(&token_id).await.unwrap().unwrap();
    assert!(
        get_oidc_refresh_token(&stored.refresh_token_id)
            .await
            .is_ok()
    );
    (token_id, stored.refresh_token_id)
}

async fn are_both_revoked(token_id: &str, refresh_token_id: &str) -> bool {
    get_oidc_access_token(token_id).await.is_err()
        && get_oidc_refresh_token(refresh_token_id).await.is_err()
}

#[test]
fn a_token_is_revoked_together_with_the_one_issued_with_it() {
    let _state = setup_test();
    let _provider = use_provider();
    block_on(async {
        store_sysop().await;
        let (token_id, refresh_token_id) = new_token_ids().await;
        revoke_access_token(&token_id).await.unwrap();
        assert!(are_both_revoked(&token_id, &refresh_token_id).await);
        revoke_access_token(&token_id).await.unwrap();

        let (token_id, refresh_token_id) = new_token_ids().await;
        revoke_refresh_token(&refresh_token_id).await.unwrap();
        assert!(are_both_revoked(&token_id, &refresh_token_id).await);
        revoke_refresh_token(&refresh_token_id).await.unwrap();
    });
}
