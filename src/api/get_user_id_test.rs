use super::testinit::{TEST_IP, TestRequest};
use super::*;
use crate::go_test;

#[test]
fn test_get_user_id() {
    let t = go_test!("TestGetUserID");
    let user = UserInfo {
        user_id: "SYSOP".into(),
        is_over18: true,
        ..Default::default()
    };
    let params = NoParams::default();
    let context = TestRequest::get(GET_USER_ID_R, &params).context();
    t.run_async("", async {
        let result = get_user_id(TEST_IP, &user, &params, &context).await;
        let expected = GetUserIDResult {
            user_id: "SYSOP".into(),
            token_user: "SYSOP".into(),
        };
        assert_eq!(result, Ok(expected));
    });
}
