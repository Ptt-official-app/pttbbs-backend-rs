use super::op::Storage as _;
use super::op::storage::StorageError;
use super::testinit::{setup_test, storage};
use crate::go_test;
use crate::gocompat::{Error, Time};
use crate::oidc::oidc::introspection::IntrospectionResponse;
use crate::oidc::oidc::userinfo::UserInfo;
use crate::oidc::oidc::{SCOPE_EMAIL, SCOPE_OPEN_ID};
use crate::schema::{self, ERR_NOT_FOUND, OIDCAuthRequest};
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_storage_userinfo_and_introspection() {
    let t = go_test!("TestStorage_UserinfoAndIntrospection");
    let _state = setup_test();

    let s = storage();

    const CLIENT_ID: &str = "test_client_id";
    const CREATE_NANO_TS: NanoTS = NanoTS(123456890000000000);
    let token = block_on(async {
        // tokens are issued with the username as subject.
        let user_id = "testUserID".into();
        schema::create_username(&user_id, "test_username", CREATE_NANO_TS)
            .await
            .unwrap();
        schema::create_user_email(&user_id, "test@localhost.dev", false, CREATE_NANO_TS)
            .await
            .unwrap();

        let mut auth_req = OIDCAuthRequest::new_by_username("test_username", CLIENT_ID);
        assert_eq!(**auth_req.get_audience(), [CLIENT_ID]);

        let subject = auth_req.get_subject().await.to_string();
        let audience = auth_req.get_audience().clone();
        let scopes = vec![SCOPE_OPEN_ID.to_string(), SCOPE_EMAIL.to_string()].into();
        s.access_token(CLIENT_ID, "", subject, audience, scopes)
            .await
            .unwrap()
    });

    t.run_async("userinfo", async {
        let mut user_info = UserInfo::default();
        s.set_userinfo_from_token(&mut user_info, &token.id, &token.subject, "")
            .await
            .unwrap();
        assert_eq!(user_info.subject, "test_username");
        assert_eq!(user_info.email, "test@localhost.dev");
    });

    t.run_async("introspection", async {
        let mut introspection = IntrospectionResponse::default();
        s.set_introspection_from_token(&mut introspection, &token.id, &token.subject, CLIENT_ID)
            .await
            .unwrap();
        assert_eq!(introspection.subject, "test_username");
        assert_eq!(introspection.client_id, CLIENT_ID);
        assert_eq!(*introspection.scope.0, [SCOPE_OPEN_ID, SCOPE_EMAIL]);
        assert!(token.expiration > Time::now());
    });

    t.run_async("introspection by other client", async {
        let mut introspection = IntrospectionResponse::default();
        let result = s
            .set_introspection_from_token(
                &mut introspection,
                &token.id,
                &token.subject,
                "other_client_id",
            )
            .await;
        let error = Error::new("token is not valid for this client");
        assert_eq!(result.unwrap_err(), StorageError::Other(error));
    });

    t.run_async("unknown user", async {
        let audience = vec![CLIENT_ID.to_string()].into();
        let scopes = vec![SCOPE_OPEN_ID.to_string()].into();
        let unknown = s
            .access_token(
                CLIENT_ID,
                "",
                "no_such_username".to_string(),
                audience,
                scopes,
            )
            .await
            .unwrap();

        let result = s
            .set_userinfo_from_token(&mut UserInfo::default(), &unknown.id, &unknown.subject, "")
            .await;
        assert_eq!(result.unwrap_err(), StorageError::Other(ERR_NOT_FOUND));
    });
}

/// A client that the token is also for learns who it was issued to.
#[test]
fn introspection_names_the_client_that_the_token_was_issued_to() {
    let _state = setup_test();
    let s = storage();
    block_on(async {
        let user_id = "testUserID".into();
        schema::create_username(&user_id, "test_username", NanoTS(1))
            .await
            .unwrap();
        schema::create_user_email(&user_id, "test@localhost.dev", false, NanoTS(1))
            .await
            .unwrap();
        let audience = ["first", "app", "last"].map(str::to_string).to_vec();
        let subject = "test_username".to_string();
        let scopes = vec![SCOPE_OPEN_ID.to_string()].into();
        let token = s.access_token("app", "", subject, audience.into(), scopes);
        let token = token.await.unwrap();
        for client in ["first", "app", "last"] {
            let mut introspection = IntrospectionResponse::default();
            s.set_introspection_from_token(&mut introspection, &token.id, "test_username", client)
                .await
                .unwrap();
            assert_eq!(introspection.client_id, "app", "{client}");
        }
    });
}
