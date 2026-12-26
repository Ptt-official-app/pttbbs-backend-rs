use super::testcases_test::{test_user_detail0, test_user_info_summary0};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;

#[test]
fn test_get_user_info_summary() {
    let t = go_test!("TestGetUserInfoSummary");
    let _state = setup_test();

    let user = UserDetail {
        update_nano_ts: test_user_info_summary0().update_nano_ts,
        ..test_user_detail0()
    };
    block_on(update_user_detail(&user)).unwrap();
    t.run_async("", async {
        let got = get_user_info_summary(&"test_userid".into()).await;
        assert_eq!(got, Ok(Some(test_user_info_summary0())));
    });
}
