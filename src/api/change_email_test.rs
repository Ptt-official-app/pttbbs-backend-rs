use super::testinit::{TEST_IP, TestRequest, setup_test};
use super::*;
use crate::go_test;
use crate::pttbbs::api::{CONTEXT_CHANGE_EMAIL, create_email_token};

#[test]
fn test_change_email() {
    let t = go_test!("TestChangeEmail");
    let _state = setup_test();
    let client_info = r#"{"c":"default_client_id","t":"app"}"#;
    let user_id = "SYSOP".into();
    let jwt = create_email_token(&user_id, client_info, "test@ptt.test", CONTEXT_CHANGE_EMAIL);
    let params = ChangeEmailParams {
        client_id: "default_client_id".into(),
        client_secret: "test_client_secret".into(),
        jwt: jwt.unwrap(),
    };
    let path = ChangeEmailPath {
        user_id: "SYSOP".into(),
    };
    let user = UserInfo {
        user_id: "SYSOP".into(),
        is_over18: true,
        ..Default::default()
    };
    let context = TestRequest::post(CHANGE_EMAIL_R, &params).context();
    t.run_async("", async {
        let result = change_email(TEST_IP, &user, &params, &path, &context).await;
        let expected = ChangeEmailResult {
            email: "test@ptt.test".into(),

            token_user: "SYSOP".into(),
        };
        assert_eq!(result, Ok(expected));
    });
}
