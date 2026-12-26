use super::testinit::{TEST_IP, TestRequest, setup_test};
use super::*;
use crate::go_test;
use crate::pttbbs::api::{CONTEXT_SET_ID_EMAIL, create_email_token};

#[test]
fn test_set_id_email() {
    let t = go_test!("TestSetIDEmail");
    let _state = setup_test();
    let client_info = r#"{"c":"default_client_id","t":"app"}"#;
    let user_id = "SYSOP".into();
    let jwt = create_email_token(&user_id, client_info, "test@ptt.test", CONTEXT_SET_ID_EMAIL);
    let params = SetIDEmailParams {
        client_id: "default_client_id".into(),
        client_secret: "test_client_secret".into(),
        jwt: jwt.unwrap(),
    };
    let path = SetIDEmailPath {
        user_id: "SYSOP".into(),
    };
    let user = UserInfo {
        user_id: "SYSOP".into(),
        is_over18: true,
        ..Default::default()
    };
    let context = TestRequest::post(SET_ID_EMAIL_R, &params).context();
    t.run_async("", async {
        let result = set_id_email(TEST_IP, &user, &params, &path, &context).await;
        let expected = SetIDEmailResult {
            email: "test@ptt.test".into(),

            token_user: "SYSOP".into(),
        };
        assert_eq!(result, Ok(expected));
    });
}
