use super::testinit::{TEST_IP, deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::apitypes::BoardSummary;
use crate::go_test;
use crate::pttbbs::ptttype::{Bid, NBRD_BOARD};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::NanoTS;

#[test]
fn test_create_board() {
    let t = go_test!("TestCreateBoard");
    let _state = setup_test();
    let sysop = api_var("testUserSYSOP_b");
    let update_nano_ts = NanoTS(123456890000000000);
    block_on(deserialize_user_detail_and_update_db_for_test(
        &sysop,
        update_nano_ts,
    ));

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = CreateBoardParams {
            brdname: "test3".into(),
            brd_class: "測試".into(),
            brd_title: "測試1".into(),
            bms: vec!["okcool".into(), "teemo".into()].into(),
            ..Default::default()
        };
        let path = CreateBoardPath { cls_bid: Bid(2) };
        let got = create_board(TEST_IP, &user, &params, &path, &Context::default()).await;
        let want = BoardSummary {
            fboard_id: "test3".into(),
            brdname: "test3".into(),
            title: "測試1".into(),
            board_type: "◎".into(),
            category: "測試".into(),
            bms: vec!["okcool".into(), "teemo".into()].into(),
            stat_attr: NBRD_BOARD,
            gid: Bid(2),
            read: true,
            bid: Bid(13),

            url: "/board/test3/articles".into(),

            token_user: "SYSOP".into(),
            ..Default::default()
        };
        assert_eq!(got, Ok(want));
    });
}
