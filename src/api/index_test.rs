use super::testinit::{TEST_IP, setup_test};
use super::*;
use crate::go_test;

#[test]
fn test_index() {
    let t = go_test!("TestIndex");
    let _state = setup_test();
    t.run_async("", async {
        let params = IndexParams::default();
        let user = UserInfo::guest(true);
        let got = index(TEST_IP, &user, &params, &Context::default()).await;
        assert_eq!(got, Ok(IndexResult { data: params }));
    });
}
