use super::testinit::{TEST_IP, TestRequest, setup_test};
use super::*;
use crate::go_test;

#[test]
fn test_attempt_set_id_email() {
    let t = go_test!("TestAttemptSetIDEmail");
    let _state = setup_test();
    let params = AttemptSetIDEmailParams {
        client_id: "default_client_id".into(),
        client_secret: "test_client_secret".into(),
        password: "123123".into(),
        email: "test@ptt.test".into(),
    };
    let path = AttemptSetIDEmailPath {
        user_id: "SYSOP".into(),
    };
    let user = UserInfo {
        user_id: "SYSOP".into(),
        is_over18: true,
        ..Default::default()
    };
    let context = TestRequest::post(ATTEMPT_SET_ID_EMAIL_R, &params).context();
    t.run_async("", async {
        let result = attempt_set_id_email(TEST_IP, &user, &params, &path, &context).await;
        let expected = AttemptSetIDEmailResult {
            user_id: "SYSOP".into(),
            email: "test@ptt.test".into(),

            token_user: "SYSOP".into(),
        };
        assert_eq!(result, Ok(expected));
    });
}
