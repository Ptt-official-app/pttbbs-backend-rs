use super::load_general_boards_test::{
    INVALID_LIMITS, sysop_reads_test1_and_test2, test1_and_test2,
};
use super::testinit::{TEST_IP, deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::apitypes;
use crate::go_test;
use crate::mockhttp;
use crate::pttbbs::ptttype::{BSORT_BY_NAME, Bid};
use crate::schema::{BoardSummary, update_board_summaries};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{NanoTS, now_nano_ts};

#[test]
fn test_load_class_boards() {
    let t = go_test!("TestLoadClassBoards");
    let _state = setup_test();
    block_on(async {
        let sysop = api_var("testUserSYSOP_b");
        deserialize_user_detail_and_update_db_for_test(&sysop, NanoTS(123456890000000000)).await;
        let chhsiao123 = api_var("testUserChhsiao123_b");
        let update_nano_ts = NanoTS(123456891000000000);
        deserialize_user_detail_and_update_db_for_test(&chhsiao123, update_nano_ts).await;
        sysop_reads_test1_and_test2().await;

        let boards = mockhttp::load_general_boards(None).boards;
        let stored = deserialize_boards_and_update_db(&boards, now_nano_ts());
        stored.await.unwrap();
        let class = BoardSummary {
            bboard_id: "3_3..........".into(),
            brdname: "3..........".into(),
            title: "市民廣場     報告  站長  ㄜ！".into(),
            board_type: "Σ".into(),
            category: "....".into(),

            gid: Bid(1),
            bid: Bid(3),
            idx_by_name: "3..........".into(),
            idx_by_class: "....@..........".into(),
            ..Default::default()
        };
        update_board_summaries(&[class], now_nano_ts())
            .await
            .unwrap();
    });

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = LoadClassBoardsParams {
            sort_by: BSORT_BY_NAME,
            ascending: true,
            max: 10,
            ..Default::default()
        };
        let path = LoadClassBoardsPath { cls_id: Bid(3) };
        let got = load_class_boards(TEST_IP, &user, &params, &path, &Context::default()).await;

        let [test1, test2] = test1_and_test2();
        let test1 = apitypes::BoardSummary {
            gid: Bid(3),
            bid: Bid(1),
            idx: "test1".into(),
            ..test1
        };
        let test2 = apitypes::BoardSummary {
            gid: Bid(3),
            bid: Bid(2),
            idx: "test2".into(),
            ..test2
        };
        let want = LoadClassBoardsResult {
            list: vec![Some(test1), Some(test2)].into(),
            next_idx: String::new(),
            token_user: "SYSOP".into(),
        };
        assert_eq!(got, Ok(want));
    });
}

/// It has no cases in Go. `go_boards_test.rs` has them.
#[test]
fn test_load_class_boards_core() {
    let _t = go_test!("Test_loadClassBoards");
}

#[test]
fn an_invalid_limit_is_refused() {
    let user = UserInfo::new("SYSOP".into(), true);
    for max in INVALID_LIMITS {
        let params = LoadClassBoardsParams {
            max,
            ..Default::default()
        };
        let (path, c) = Default::default();
        let got = block_on(load_class_boards("localhost", &user, &params, &path, &c));
        assert_eq!(got, Err(Failure::new(400, ERR_INVALID_LIMIT)), "{max}");
    }
}
