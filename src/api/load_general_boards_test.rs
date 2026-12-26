use super::testinit::setup_test;
use super::*;
use crate::apitypes::BoardSummary;
use crate::go_test;
use crate::pttbbs::ptttype::{Bid, NBRD_BOARD};
use crate::schema::{UserReadBoard, update_user_read_boards};
use crate::testutil::block_on;
use crate::types::NanoTS;
use crate::types::Time8;

pub const INVALID_LIMITS: [isize; 4] = [-1, 0, MAX_LIMIT + 1, 1 << 62];

/// SYSOP has read test1 after its last post, and test2 before.
pub async fn sysop_reads_test1_and_test2() {
    let read_update_nano_ts = NanoTS(1234567891000000000);
    let read = |bboard_id: &str| UserReadBoard {
        user_id: "SYSOP".into(),
        bboard_id: bboard_id.into(),
        read_update_nano_ts,
    };
    let read = [read("1_test1"), read("2_test2")];
    update_user_read_boards(&read, read_update_nano_ts)
        .await
        .unwrap();
}

/// The boards of the mock, without what only some of the lists have.
pub fn test1_and_test2() -> [BoardSummary; 2] {
    let test1 = BoardSummary {
        fboard_id: "test1".into(),
        brdname: "test1".into(),
        title: "測試1".into(),
        board_type: "◎".into(),
        category: "測試".into(),
        n_user: 100,
        bms: vec!["okcool".into(), "teemo".into()].into(),
        read: true,
        total: 123,

        last_post_time: Time8(1234567890),
        stat_attr: NBRD_BOARD,

        url: "/board/test1/articles".into(),
        ..Default::default()
    };
    let test2 = BoardSummary {
        fboard_id: "test2".into(),
        brdname: "test2".into(),
        title: "測試2".into(),
        n_user: 101,
        bms: vec!["okcool2".into(), "teemo2".into()].into(),
        read: false,
        total: 124,

        last_post_time: Time8(1300000000),

        url: "/board/test2/articles".into(),
        ..test1.clone()
    };
    [test1, test2]
}

#[test]
fn test_load_general_boards() {
    let t = go_test!("TestLoadGeneralBoards");
    let _state = setup_test();
    block_on(sysop_reads_test1_and_test2());

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = LoadGeneralBoardsParams::new();
        let got = load_general_boards("localhost", &user, &params, &Context::default()).await;

        let [test1, test2] = test1_and_test2();
        let test1 = BoardSummary {
            gid: Bid(3),
            bid: Bid(1),
            idx: "test1".into(),
            fav: true,
            ..test1
        };
        let test2 = BoardSummary {
            gid: Bid(3),
            bid: Bid(2),
            idx: "test2".into(),
            ..test2
        };
        let want = LoadGeneralBoardsResult {
            list: vec![Some(test1), Some(test2)].into(),
            next_idx: "test3".into(),
            token_user: "SYSOP".into(),
        };
        assert_eq!(got, Ok(want));
    });
}

#[test]
fn an_invalid_limit_is_refused() {
    let user = UserInfo::new("SYSOP".into(), true);
    for max in INVALID_LIMITS {
        let params = LoadGeneralBoardsParams {
            max,
            ..Default::default()
        };
        let got = block_on(load_general_boards(
            "localhost",
            &user,
            &params,
            &Context::default(),
        ));
        assert_eq!(got, Err(Failure::new(400, ERR_INVALID_LIMIT)), "{max}");
    }
}
