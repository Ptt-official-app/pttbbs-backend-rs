use super::testcases_test::{test_user_detail0, test_user_info_summary0};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;

#[test]
fn test_get_user_nickname() {
    let t = go_test!("TestGetUserNickname");
    let _state = setup_test();

    let user = UserDetail {
        update_nano_ts: test_user_info_summary0().update_nano_ts,
        ..test_user_detail0()
    };
    block_on(update_user_detail(&user)).unwrap();
    t.run_async("", async {
        let got = get_user_name_info(&"test_userid".into()).await.unwrap();
        assert_eq!(got.unwrap().nickname, "test_nickname");
    });
}
