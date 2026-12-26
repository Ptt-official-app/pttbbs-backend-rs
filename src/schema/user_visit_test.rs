use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::now_nano_ts;

#[test]
fn test_calculate_all_user_visit_counts() {
    let t = go_test!("TestCalculateAllUserVisitCounts");
    let _state = setup_test();

    let user_visit = UserVisit {
        user_id: "".into(),
        action: "test".into(),
        update_nano_ts: now_nano_ts(),
    };
    block_on(update_user_visit(&user_visit)).unwrap();
    t.run_async("test get 1 user visit count", async {
        assert_eq!(calculate_all_user_visit_counts().await, Ok(1));
    });
}
