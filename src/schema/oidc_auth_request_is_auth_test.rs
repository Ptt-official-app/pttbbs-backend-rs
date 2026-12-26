use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Time;
use crate::oidc::oidc::AuthRequest;
use crate::testutil::block_on;

fn auth_request(id: &str) -> OIDCAuthRequest {
    let oidc_request = AuthRequest {
        client_id: "client".to_string(),
        ..Default::default()
    };
    OIDCAuthRequest {
        id: id.to_string(),
        ..OIDCAuthRequest::new(&oidc_request, "")
    }
}

/// The auth request is created by the authorize endpoint without a user;
/// the user is bound to it only after login (set_auth_request_is_auth).
#[test]
fn test_oidc_auth_request_set_auth_request_is_auth() {
    let _t = go_test!("TestOIDCAuthRequest_SetAuthRequestIsAuth");
    let _state = setup_test();
    block_on(async {
        let auth_req = auth_request("auth-request-is-auth");
        save_auth_request(&auth_req).await.unwrap();

        let mut before = get_oidc_auth_request_by_request_id(&auth_req.id)
            .await
            .unwrap();
        assert!(!before.done().await);
        assert_eq!(before.get_subject().await, "");
        assert_eq!(before.get_auth_time().await, Time::default());

        let start = Time::now();
        set_auth_request_is_auth(&auth_req.id, "user")
            .await
            .unwrap();

        let mut after = get_oidc_auth_request_by_request_id(&auth_req.id)
            .await
            .unwrap();
        assert!(after.done().await);
        assert_eq!(after.get_subject().await, "user");
        assert!(after.get_auth_time().await >= Time::from_unix(start.unix(), 0));

        // another auth request is not affected.
        let other = auth_request("auth-request-other");
        save_auth_request(&other).await.unwrap();
        let mut got = get_oidc_auth_request_by_request_id(&other.id)
            .await
            .unwrap();
        assert!(!got.done().await);
        assert_eq!(got.get_subject().await, "");
    });
}
