use super::testinit::setup_test;
use super::*;
use crate::boardd;
use crate::go_test;
use crate::gocompat::Slice;
use crate::mockhttp::load_general_boards;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::{BSORT_BY_CLASS, BSORT_BY_NAME, Bid, BrdAttr};
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

/// What Go makes of the boards that the mocked backend answers with.
pub(super) async fn general_board_summaries(update_nano_ts: NanoTS) -> Vec<BoardSummary> {
    let mut summaries = Vec::new();
    for each in load_general_boards(None).boards {
        summaries.push(BoardSummary::new(&each.unwrap(), update_nano_ts).await);
    }
    summaries
}

pub(super) fn users(user_ids: [&str; 2]) -> Slice<UUserID> {
    user_ids.map(UUserID::from).into_iter().collect()
}

pub(super) fn board_summary1(update_nano_ts: NanoTS) -> BoardSummary {
    BoardSummary {
        bboard_id: "1_test1".into(),
        brdname: "test1".into(),
        title: "測試1".into(),
        board_type: "◎".into(),
        category: "測試".into(),
        bms: users(["okcool", "teemo"]),
        total: 123,
        n_user: 100,
        last_post_time: NanoTS(1234567890000000000),
        update_nano_ts,
        is_over18_update_nano_ts: update_nano_ts,
        gid: Bid(3),
        bid: Bid(1),
        idx_by_name: "test1".into(),
        idx_by_class: "tPq41Q@test1".into(),
        ..Default::default()
    }
}

pub(super) fn board_summary2(update_nano_ts: NanoTS) -> BoardSummary {
    BoardSummary {
        bboard_id: "2_test2".into(),
        brdname: "test2".into(),
        title: "測試2".into(),
        board_type: "◎".into(),
        category: "測試".into(),
        bms: users(["okcool2", "teemo2"]),
        total: 124,
        n_user: 101,
        last_post_time: NanoTS(1300000000000000000),
        update_nano_ts,
        is_over18_update_nano_ts: update_nano_ts,
        gid: Bid(3),
        bid: Bid(2),
        idx_by_name: "test2".into(),
        idx_by_class: "tPq41Q@test2".into(),
        ..Default::default()
    }
}

#[test]
fn test_update_board_summaries() {
    let t = go_test!("TestUpdateBoardSummaries");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts();
    let board_summaries0 = block_on(general_board_summaries(update_nano_ts));

    let board_summary0 = board_summary1(update_nano_ts);
    let board_summary1 = board_summary2(update_nano_ts);
    let board_summary2 = BoardSummary {
        bboard_id: "3_test3".into(),
        brdname: "test3".into(),
        title: "測試3".into(),
        board_type: "◎".into(),
        category: "CPBL".into(),
        bms: users(["okcool3", "teemo3"]),
        total: 125,
        last_post_time: NanoTS(1300000000000000000),
        update_nano_ts,
        is_over18_update_nano_ts: update_nano_ts,
        gid: Bid(3),
        bid: Bid(3),
        idx_by_name: "test3".into(),
        idx_by_class: "tPq41Q@test3".into(),
        ..Default::default()
    };
    let board_summaries1 = vec![board_summary1.clone(), board_summary2.clone()];

    let board_summary3 = BoardSummary {
        bboard_id: "2_test2".into(),
        brdname: "test2".into(),
        title: "測試4".into(),
        board_type: "◎".into(),
        category: "CPBL".into(),
        bms: users(["okcool4", "teemo4"]),
        total: 125,
        last_post_time: NanoTS(1300000000000000000),
        update_nano_ts,
        is_over18_update_nano_ts: update_nano_ts,
        gid: Bid(3),
        bid: Bid(2),
        idx_by_name: "test2".into(),
        idx_by_class: "tPq41Q@test2".into(),
        ..Default::default()
    };
    let board_summaries2 = vec![board_summary2.clone(), board_summary3.clone()];

    let update_nano_ts1 = now_nano_ts();
    let board_summary4 = BoardSummary {
        update_nano_ts: update_nano_ts1,
        ..board_summary3
    };
    let board_summaries3 = vec![board_summary2.clone(), board_summary4.clone()];

    let cases = [
        (
            board_summaries0.clone(),
            update_nano_ts,
            "1_test1",
            board_summary0,
        ),
        (
            board_summaries0,
            update_nano_ts,
            "2_test2",
            board_summary1.clone(),
        ),
        (board_summaries1, update_nano_ts, "3_test3", board_summary2),
        (board_summaries2, update_nano_ts, "2_test2", board_summary1),
        (board_summaries3, update_nano_ts1, "2_test2", board_summary4),
    ];
    for (board_summaries, update_nano_ts, bboard_id, expected) in cases {
        t.run_async("", async {
            let result = update_board_summaries(&board_summaries, update_nano_ts).await;
            assert_eq!(result, Ok(()));
            let got = get_board_summary(&bboard_id.into()).await;
            assert_eq!(got, Ok(Some(expected)));
        });
    }
}

#[test]
fn test_get_board_summaries_by_cls_id() {
    let t = go_test!("TestGetBoardSummariesByClsID");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts();
    let summaries = block_on(general_board_summaries(update_nano_ts));
    block_on(update_board_summaries(&summaries, update_nano_ts)).unwrap();

    let expected = [
        board_summary1(update_nano_ts),
        board_summary2(update_nano_ts),
    ];
    let cases = [
        ("", true, BSORT_BY_CLASS, &expected[..]),
        ("test1", true, BSORT_BY_NAME, &expected[..]),
        ("test1", false, BSORT_BY_NAME, &expected[..1]),
    ];
    for (start_idx, is_asc, sort_by, expected) in cases {
        t.run_async("", async {
            let got = get_board_summaries_by_cls_id(Bid(3), start_idx, is_asc, 100, sort_by).await;
            assert_eq!(&*got.unwrap(), expected);
        });
    }
}

/// The Go test of the same case is commented out.
#[test]
fn a_board_of_boardd_becomes_a_summary() {
    let _state = setup_test();
    let board = boardd::Board {
        raw_moderators: "okcool/teemo".into(),
        name: "test".into(),
        bclass: "測試".into(),
        bid: 7,
        title: "這裡是測試板".into(),
        num_users: 12345,
        num_posts: 234,
        parent: 1,
        ..Default::default()
    };
    let parent = BoardSummary {
        bboard_id: "1_test1".into(),
        bid: Bid(1),
        ..Default::default()
    };
    let got = block_on(async {
        update_board_summaries(&[parent], NanoTS(1)).await.unwrap();
        new_board_summary_from_pb_board(&board, NanoTS(1234567890000000000)).await
    });
    let expected = BoardSummary {
        bboard_id: "7_test".into(),
        brdname: "test".into(),
        title: "這裡是測試板".into(),
        category: "測試".into(),
        bms: users(["okcool", "teemo"]),
        total: 234,
        n_user: 12345,
        parent_id: "1_test1".into(),
        gid: Bid(1),
        bid: Bid(7),
        idx_by_name: "test".into(),
        idx_by_class: "tPq41Q@test".into(),
        board_type: "◎".into(),
        update_nano_ts: NanoTS(1234567890000000000),
        is_over18_update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    };
    assert_eq!(got, expected);
}

#[test]
fn a_board_of_the_web_version_is_popular() {
    let got = new_board_summary_from_ptt_web(
        "test",
        "測試",
        "◎",
        "分類",
        1,
        2,
        NanoTS(3),
        true,
        NanoTS(4),
        NanoTS(5),
    );
    let expected = BoardSummary {
        bboard_id: "test".into(),
        brdname: "test".into(),
        title: "測試".into(),
        brd_attr: BrdAttr(0),
        board_type: "◎".into(),
        category: "分類".into(),
        n_user: 1,
        total: 2,
        last_post_time: NanoTS(3),
        is_popular: true,
        is_over18: true,
        is_over18_update_nano_ts: NanoTS(4),
        update_nano_ts: NanoTS(5),
        ..Default::default()
    };
    assert_eq!(got, Ok(expected));
}
