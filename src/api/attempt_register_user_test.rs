use super::testinit::{TEST_IP, TestRequest, setup_test};
use super::*;
use crate::go_test;

#[test]
fn test_attempt_register_user() {
    let t = go_test!("TestAttemptRegisterUser");
    let _state = setup_test();
    let params = AttemptRegisterUserParams {
        email: "test2@ptt.test".into(),
    };
    let user = UserInfo {
        user_id: "temp".into(),
        ..Default::default()
    };
    let context = TestRequest::post(ATTEMPT_REGISTER_USER_R, &params).context();
    t.run_async("", async {
        let result = attempt_register_user(TEST_IP, &user, &params, &context).await;
        assert_eq!(result, Ok(AttemptRegisterUserResult::default()));
    });
}
