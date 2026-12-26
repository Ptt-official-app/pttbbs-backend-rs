use super::testcases_test::test_fav_meta0;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_get_user_favorites_meta_summary() {
    let t = go_test!("TestGetUserFavoritesMetaSummary");
    let _state = setup_test();

    block_on(update_user_favorites_meta(&test_fav_meta0())).unwrap();
    let expected = UserFavoritesMetaSummary {
        user_id: "SYSOP".into(),
        double_buffer_idx: 0,
        mtime: NanoTS(1234567890000000000),
    };
    t.run_async("", async {
        let got = get_user_favorites_meta_summary(&"SYSOP".into()).await;
        assert_eq!(got, Ok(expected));
    });
}
