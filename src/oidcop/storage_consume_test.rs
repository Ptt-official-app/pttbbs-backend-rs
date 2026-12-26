use std::sync::Arc;

use tokio::task::JoinSet;

use super::op::Storage as _;
use super::testinit::{setup_test, storage};
use crate::go_test;
use crate::gocompat::{Duration, Time};
use crate::oidc::oidc::{AuthRequest, CODE_CHALLENGE_METHOD_S256, SCOPE_OPEN_ID};
use crate::schema::{self, ERR_NOT_FOUND, OIDCAuthRequest, OIDCRefreshToken};
use crate::testutil::block_on;

/// small enough to stay within the redis timeout of the test environment.
const TEST_CONCURRENCY: usize = 5;

/// How many of the calls that run at the same time succeed.
async fn count_success<F, E>(call: impl Fn(usize) -> F) -> usize
where
    F: Future<Output = Result<(), E>> + Send + 'static,
    E: Send + 'static,
{
    let mut calls = JoinSet::new();
    for i in 0..TEST_CONCURRENCY {
        calls.spawn(call(i));
    }
    let results = calls.join_all().await;
    results.iter().filter(|result| result.is_ok()).count()
}

#[test]
fn test_storage_auth_request_by_code_single_use() {
    let _t = go_test!("TestStorage_AuthRequestByCode_SingleUse");
    let _state = setup_test();

    let s = Arc::new(storage());
    block_on(async {
        let mut auth_req = OIDCAuthRequest::new(
            &AuthRequest {
                client_id: "test_client_id".to_string(),
                code_challenge: "test_challenge".to_string(),
                code_challenge_method: CODE_CHALLENGE_METHOD_S256.into(),
                ..Default::default()
            },
            "test_username",
        );
        auth_req.id = "test_request_id".to_string();
        schema::save_auth_request(&auth_req).await.unwrap();
        s.save_auth_code(&auth_req.id, "test_code").await.unwrap();

        let success = count_success(|_| {
            let s = s.clone();
            async move { s.auth_request_by_code("test_code").await.map(|_| ()) }
        });
        assert_eq!(success.await, 1);

        // the code stays unusable after the request is deleted, and delete_auth_request does not
        // need the code.
        s.delete_auth_request(&auth_req.id).await.unwrap();
        assert!(s.auth_request_by_code("test_code").await.is_err());
    });
}

#[test]
fn test_storage_renew_refresh_token_single_use() {
    let _t = go_test!("TestStorage_renewRefreshToken_SingleUse");
    let _state = setup_test();

    let s = Arc::new(storage());
    block_on(async {
        let refresh_token = OIDCRefreshToken {
            id: "test_refresh_token".to_string(),
            token: "test_refresh_token".to_string(),
            subject: "test_username".to_string(),
            application_id: "test_client_id".to_string(),
            expiration: Time::now() + Duration::from_secs(60 * 60),
            scopes: vec![SCOPE_OPEN_ID.to_string()].into(),
            ..Default::default()
        };
        schema::set_oidc_refresh_token(&refresh_token)
            .await
            .unwrap();

        let success = count_success(|i| {
            let s = s.clone();
            async move {
                let new_token = format!("new_refresh_token_{i}");
                s.renew_refresh_token("test_refresh_token", &new_token, "new_access_token")
                    .await
            }
        });
        assert_eq!(success.await, 1);

        let old = schema::get_oidc_refresh_token("test_refresh_token").await;
        assert_eq!(old.unwrap_err(), ERR_NOT_FOUND);
    });
}
