use super::testinit::{TEST_IP, TestRequest, setup_test};
use super::*;
use crate::go_test;

#[test]
fn test_get_user_visit_count() {
    let t = go_test!("TestGetUserVisitCount");
    let _state = setup_test();
    let user = UserInfo {
        user_id: guest_id(),
        ..Default::default()
    };
    let params = NoParams::default();
    let context = TestRequest::get(GET_USER_VISIT_COUNT_R, &params).context();
    t.run_async("test get user visit count is available", async {
        let result = get_user_visit_count(TEST_IP, &user, &params, &context).await;
        assert_eq!(result, Ok(GetUserVisitCountResult::default()));
    });
}
