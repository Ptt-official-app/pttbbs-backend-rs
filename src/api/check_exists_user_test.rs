use super::testinit::{TEST_IP, TestRequest, setup_test};
use super::*;
use crate::go_test;

#[test]
fn test_check_exists_user() {
    let t = go_test!("TestCheckExistsUser");
    let _state = setup_test();
    let params = CheckExistsUserParams {
        client_id: "default_client_id".into(),
        client_secret: "test_client_secret".into(),
        username: "SYSOP2".into(),
    };
    let user = UserInfo {
        user_id: guest_id(),
        is_over18: true,
        ..Default::default()
    };
    let context = TestRequest::post(CHECK_EXISTS_USER_R, &params).context();
    t.run_async("", async {
        let result = check_exists_user(TEST_IP, &user, &params, &context).await;
        assert_eq!(result, Ok(CheckExistsUserResult { is_exists: false }));
    });
}
