use super::testinit::{TEST_IP, TestRequest, setup_test};
use super::*;
use crate::go_test;

#[test]
fn test_change_passwd() {
    let t = go_test!("TestChangePasswd");
    let _state = setup_test();
    let params = ChangePasswdParams {
        client_id: "default_client_id".into(),
        client_secret: "test_client_secret".into(),
        orig_password: "123123".into(),
        password: "123124".into(),
        password_confirm: "123124".into(),
    };
    let path = ChangePasswdPath {
        user_id: "SYSOP".into(),
    };
    let user = UserInfo {
        user_id: "SYSOP".into(),
        is_over18: true,
        ..Default::default()
    };
    let context = TestRequest::post(CHANGE_PASSWD_R, &params).context();
    t.run_async("", async {
        let result = change_passwd(TEST_IP, &user, &params, &path, &context).await;
        let result = result.unwrap();
        let expected = ChangePasswdResult {
            username: "SYSOP".into(),
            token_type: "bearer".into(),
            access_token: result.access_token.clone(),
            ..Default::default()
        };
        assert_eq!(result, expected);
    });
}
