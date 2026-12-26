use super::testcases_test::test_user_detail0;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;

#[test]
fn test_get_user_new_info() {
    let t = go_test!("TestGetUserNewInfo");
    let _state = setup_test();

    block_on(update_user_detail(&test_user_detail0())).unwrap();
    t.run_async("", async {
        let got = get_user_new_info(&"test_userid".into()).await;
        assert_eq!(got, Ok(Some(UserNewInfo::default())));
    });
}
