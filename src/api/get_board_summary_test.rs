use super::get_board_detail_test::store_users_and_test1;
use super::load_general_boards_test::test1_and_test2;
use super::testinit::{TEST_IP, setup_test};
use super::*;
use crate::apitypes::BoardSummary;
use crate::go_test;
use crate::schema::{UserReadBoard, update_user_read_boards};
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_get_board_summary() {
    let t = go_test!("TestGetBoardSummary");
    let _state = setup_test();
    block_on(async {
        store_users_and_test1().await;
        let read_update_nano_ts = NanoTS(1234567891000000000);
        let read = UserReadBoard {
            user_id: "SYSOP".into(),
            bboard_id: "1_test1".into(),
            read_update_nano_ts,
        };
        update_user_read_boards(&[read], read_update_nano_ts)
            .await
            .unwrap();
    });

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = GetBoardSummaryParams {};
        let path = GetBoardSummaryPath {
            fboard_id: "test1".into(),
        };
        let got = get_board_summary(TEST_IP, &user, &params, &path, &Context::default()).await;
        let [test1, _] = test1_and_test2();
        let want = BoardSummary {
            token_user: "SYSOP".into(),
            ..test1
        };
        assert_eq!(got, Ok(Some(want)));
    });
}
