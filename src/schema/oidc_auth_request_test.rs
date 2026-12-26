use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Duration;
use crate::oidc::oidc::{AuthRequest, CODE_CHALLENGE_METHOD_S256};
use crate::testutil::block_on;

#[test]
fn test_save_auth_request_without_code_challenge() {
    let _t = go_test!("TestSaveAuthRequest_withoutCodeChallenge");
    let _state = setup_test();

    // authorization request without PKCE: no code_challenge.
    let oidc_request = AuthRequest {
        client_id: "client".to_string(),
        ..Default::default()
    };
    let mut auth_req = OIDCAuthRequest::new(&oidc_request, "user");
    auth_req.id = "auth-request-id".to_string();
    assert_eq!(auth_req.code_challenge, None);
    block_on(async {
        save_auth_request(&auth_req).await.unwrap();

        let got = get_oidc_auth_request_by_request_id(&auth_req.id)
            .await
            .unwrap();
        assert_eq!(got.client_id, "client");

        delete_oidc_auth_request(&auth_req.id).await.unwrap();
    });
}

#[test]
fn test_save_auth_request_with_code_challenge() {
    let _t = go_test!("TestSaveAuthRequest_withCodeChallenge");
    let _state = setup_test();

    let oidc_request = AuthRequest {
        client_id: "client".to_string(),
        code_challenge: "challenge".to_string(),
        code_challenge_method: CODE_CHALLENGE_METHOD_S256.into(),
        ..Default::default()
    };
    let mut auth_req = OIDCAuthRequest::new(&oidc_request, "user");
    auth_req.id = "auth-request-id2".to_string();
    block_on(async {
        save_auth_request(&auth_req).await.unwrap();
        delete_oidc_auth_request(&auth_req.id).await.unwrap();
    });
}

#[test]
fn unknown_prompts_are_dropped() {
    let prompts = ["login", "unknown", "", "none"].map(String::from);
    assert_eq!(*prompt_to_internal(&prompts), ["login", "none"]);
    assert!(!prompt_to_internal(&[]).is_nil());
}

#[test]
fn max_age_is_in_seconds() {
    assert_eq!(max_age_to_internal(None), Duration(0));
    assert_eq!(max_age_to_internal(Some(90)), Duration(90_000_000_000));
}
