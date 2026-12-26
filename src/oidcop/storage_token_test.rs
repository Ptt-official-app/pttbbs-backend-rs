use super::op::Storage as _;
use super::op::storage::{StorageError, TokenRequest};
use super::testinit::{setup_test, storage};
use super::{ERR_INVALID_TOKEN, Storage};
use crate::go_test;
use crate::gocompat::{Duration, Time};
use crate::oidc::oidc::{AuthRequest, ErrorType, PROMPT_NONE, SCOPE_OPEN_ID, new_error};
use crate::schema::{
    self, ERR_NOT_FOUND, OIDCAccessToken, OIDCAuthRequest, OIDCRefreshTokenRequest,
};
use crate::testutil::block_on;

const TEST_CLIENT_ID: &str = "test_client_id";
const TEST_OTHER_CLIENT_ID: &str = "other_client_id";
const TEST_USERNAME: &str = "test_username";

/// Issues tokens through the code flow (scope offline_access).
async fn test_issue_tokens(s: &Storage, client_id: &str) -> (String, String) {
    let mut auth_req = OIDCAuthRequest::new_by_username(TEST_USERNAME, client_id);
    let (access_token_id, refresh_token_id, _) = s
        .create_access_and_refresh_tokens(TokenRequest::Auth(&mut auth_req), "")
        .await
        .unwrap();
    assert!(!access_token_id.is_empty());
    assert!(!refresh_token_id.is_empty());
    (access_token_id, refresh_token_id)
}

async fn get_access_token(access_token_id: &str) -> OIDCAccessToken {
    let access_token = schema::get_oidc_access_token(access_token_id).await;
    access_token.unwrap().unwrap()
}

async fn test_access_token_exists(access_token_id: &str) -> bool {
    let access_token = schema::get_oidc_access_token(access_token_id).await;
    if let Err(e) = &access_token {
        assert_eq!(*e, ERR_NOT_FOUND);
    }
    access_token.is_ok()
}

async fn test_refresh_token_exists(refresh_token_id: &str) -> bool {
    let refresh_token = schema::get_oidc_refresh_token(refresh_token_id).await;
    if let Err(e) = &refresh_token {
        assert_eq!(*e, ERR_NOT_FOUND);
    }
    refresh_token.is_ok()
}

async fn access_tokens() -> Vec<OIDCAccessToken> {
    schema::get_oidc_access_tokens_by_subject_and_client_id(TEST_USERNAME, TEST_CLIENT_ID)
        .await
        .unwrap()
}

#[test]
fn test_storage_create_access_and_refresh_tokens() {
    let _t = go_test!("TestStorage_CreateAccessAndRefreshTokens");
    let _state = setup_test();

    let s = storage();
    block_on(async {
        let (access_token_id, refresh_token_id) = test_issue_tokens(&s, TEST_CLIENT_ID).await;

        let access_token = get_access_token(&access_token_id).await;
        assert_eq!(access_token.application_id, TEST_CLIENT_ID);
        assert_eq!(access_token.subject, TEST_USERNAME);
        assert_eq!(access_token.refresh_token_id, refresh_token_id);

        let refresh_token = schema::get_oidc_refresh_token(&refresh_token_id)
            .await
            .unwrap();
        assert_eq!(refresh_token.application_id, TEST_CLIENT_ID);
        assert_eq!(refresh_token.subject, TEST_USERNAME);
        assert_eq!(refresh_token.access_token, access_token_id);

        // refresh: the refresh token and its access token are rotated.
        let mut req = s
            .token_request_by_refresh_token(&refresh_token_id)
            .await
            .unwrap();
        let (new_access_token_id, new_refresh_token_id, _) = s
            .create_access_and_refresh_tokens(TokenRequest::Refresh(&mut req), &refresh_token_id)
            .await
            .unwrap();
        assert_ne!(new_refresh_token_id, refresh_token_id);

        assert!(!test_access_token_exists(&access_token_id).await);
        assert!(!test_refresh_token_exists(&refresh_token_id).await);

        let new_access_token = get_access_token(&new_access_token_id).await;
        assert_eq!(new_access_token.subject, TEST_USERNAME);
        assert_eq!(new_access_token.refresh_token_id, new_refresh_token_id);

        let new_refresh_token = schema::get_oidc_refresh_token(&new_refresh_token_id)
            .await
            .unwrap();
        assert_eq!(new_refresh_token.access_token, new_access_token_id);
        assert_eq!(new_refresh_token.application_id, TEST_CLIENT_ID);

        // the old refresh token can not be used again, and no access token is left behind.
        let again = s
            .create_access_and_refresh_tokens(TokenRequest::Refresh(&mut req), &refresh_token_id)
            .await;
        assert_eq!(again.unwrap_err(), StorageError::Other(ERR_NOT_FOUND));

        let tokens = access_tokens().await;
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].id, new_access_token_id);
    });
}

#[test]
fn test_storage_create_access_and_refresh_tokens_expired_refresh_token() {
    let _t = go_test!("TestStorage_CreateAccessAndRefreshTokens_expiredRefreshToken");
    let _state = setup_test();

    let s = storage();
    block_on(async {
        let (access_token_id, refresh_token_id) = test_issue_tokens(&s, TEST_CLIENT_ID).await;

        let mut refresh_token = schema::get_oidc_refresh_token(&refresh_token_id)
            .await
            .unwrap();
        refresh_token.expiration = Time::now() + Duration::from_secs(-60);
        schema::set_oidc_refresh_token(&refresh_token)
            .await
            .unwrap();

        let mut req = OIDCRefreshTokenRequest::new(refresh_token);
        let result = s
            .create_access_and_refresh_tokens(TokenRequest::Refresh(&mut req), &refresh_token_id)
            .await;
        assert_eq!(result.unwrap_err(), StorageError::Other(ERR_INVALID_TOKEN));

        assert!(!test_access_token_exists(&access_token_id).await);
        assert!(!test_refresh_token_exists(&refresh_token_id).await);
        assert!(access_tokens().await.is_empty());
    });
}

#[test]
fn test_storage_create_access_token() {
    let _t = go_test!("TestStorage_CreateAccessToken");
    let _state = setup_test();

    let s = storage();
    block_on(async {
        // implicit flow: the token belongs to the client of the auth request.
        let mut auth_req = OIDCAuthRequest::new_by_username(TEST_USERNAME, TEST_CLIENT_ID);
        let (access_token_id, _) = s
            .create_access_token(TokenRequest::Auth(&mut auth_req))
            .await
            .unwrap();

        let access_token = get_access_token(&access_token_id).await;
        assert_eq!(access_token.application_id, TEST_CLIENT_ID);
        assert_eq!(access_token.subject, TEST_USERNAME);
        assert_eq!(access_token.refresh_token_id, "");
    });
}

#[test]
fn test_storage_get_refresh_token_info() {
    let _t = go_test!("TestStorage_GetRefreshTokenInfo");
    let _state = setup_test();

    let s = storage();
    block_on(async {
        let (_, refresh_token_id) = test_issue_tokens(&s, TEST_CLIENT_ID).await;

        let (user_id, token_id) = s
            .get_refresh_token_info(TEST_CLIENT_ID, &refresh_token_id)
            .await
            .unwrap();
        assert_eq!(user_id, TEST_USERNAME);
        assert_eq!(token_id, refresh_token_id);

        let other_client = s
            .get_refresh_token_info(TEST_OTHER_CLIENT_ID, &refresh_token_id)
            .await;
        assert_eq!(other_client.unwrap_err(), StorageError::InvalidRefreshToken);

        let unknown = s
            .get_refresh_token_info(TEST_CLIENT_ID, "no_such_token")
            .await;
        assert_eq!(unknown.unwrap_err(), StorageError::Other(ERR_NOT_FOUND));
    });
}

#[test]
fn test_storage_revoke_token() {
    let t = go_test!("TestStorage_RevokeToken");
    let _state = setup_test();

    let s = storage();

    t.run_async("access token by other client", async {
        let (access_token_id, _) = test_issue_tokens(&s, TEST_CLIENT_ID).await;

        let result = s
            .revoke_token(&access_token_id, TEST_USERNAME, TEST_OTHER_CLIENT_ID)
            .await;
        assert_eq!(result.unwrap_err().error_type, ErrorType::InvalidClient);
        assert!(test_access_token_exists(&access_token_id).await);
    });

    t.run_async("access token", async {
        let (access_token_id, refresh_token_id) = test_issue_tokens(&s, TEST_CLIENT_ID).await;

        s.revoke_token(&access_token_id, TEST_USERNAME, TEST_CLIENT_ID)
            .await
            .unwrap();
        assert!(!test_access_token_exists(&access_token_id).await);
        assert!(test_refresh_token_exists(&refresh_token_id).await);
    });

    t.run_async("refresh token by other client", async {
        let (access_token_id, refresh_token_id) = test_issue_tokens(&s, TEST_CLIENT_ID).await;

        let result = s
            .revoke_token(&refresh_token_id, TEST_USERNAME, TEST_OTHER_CLIENT_ID)
            .await;
        assert_eq!(result.unwrap_err().error_type, ErrorType::InvalidClient);
        assert!(test_refresh_token_exists(&refresh_token_id).await);
        assert!(test_access_token_exists(&access_token_id).await);
    });

    t.run_async("refresh token also revokes its access token", async {
        let (access_token_id, refresh_token_id) = test_issue_tokens(&s, TEST_CLIENT_ID).await;

        s.revoke_token(&refresh_token_id, TEST_USERNAME, TEST_CLIENT_ID)
            .await
            .unwrap();
        assert!(!test_refresh_token_exists(&refresh_token_id).await);
        assert!(!test_access_token_exists(&access_token_id).await);
    });

    t.run_async("unknown token", async {
        s.revoke_token("no_such_token", TEST_USERNAME, TEST_CLIENT_ID)
            .await
            .unwrap();
    });
}

#[test]
fn test_storage_terminate_session() {
    let _t = go_test!("TestStorage_TerminateSession");
    let _state = setup_test();

    let s = storage();
    block_on(async {
        let tokens = [
            test_issue_tokens(&s, TEST_CLIENT_ID).await,
            test_issue_tokens(&s, TEST_CLIENT_ID).await,
        ];
        let other = test_issue_tokens(&s, TEST_OTHER_CLIENT_ID).await;

        s.terminate_session(TEST_USERNAME, TEST_CLIENT_ID)
            .await
            .unwrap();

        for (access_token_id, refresh_token_id) in &tokens {
            assert!(!test_access_token_exists(access_token_id).await);
            assert!(!test_refresh_token_exists(refresh_token_id).await);
        }

        // the session with the other client is kept.
        assert!(test_access_token_exists(&other.0).await);
        assert!(test_refresh_token_exists(&other.1).await);
    });
}

#[test]
fn test_storage_create_auth_request() {
    let _t = go_test!("TestStorage_CreateAuthRequest");
    let _state = setup_test();

    let s = storage();
    block_on(async {
        let auth_req = AuthRequest {
            client_id: TEST_CLIENT_ID.to_string(),
            prompt: vec![PROMPT_NONE.to_string()].into(),
            ..Default::default()
        };
        let result = s.create_auth_request(&auth_req, "").await;
        let login_required = new_error(ErrorType::LoginRequired);
        assert_eq!(result.unwrap_err(), StorageError::Oidc(login_required));

        let auth_req = AuthRequest {
            client_id: TEST_CLIENT_ID.to_string(),
            state: "test_state".to_string(),
            scopes: vec![SCOPE_OPEN_ID.to_string()].into(),
            ..Default::default()
        };
        let req = s.create_auth_request(&auth_req, "").await.unwrap();
        assert_ne!(req.get_id(), "");

        let mut got = s.auth_request_by_id(req.get_id()).await.unwrap();
        assert_eq!(got.get_client_id(), TEST_CLIENT_ID);
        assert_eq!(got.get_state(), "test_state");
        assert_eq!(**got.get_audience(), [TEST_CLIENT_ID]);
        assert!(!got.done().await);
    });
}
