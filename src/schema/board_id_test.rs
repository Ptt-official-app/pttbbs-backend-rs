use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::ptttype::Bid;
use crate::testutil::block_on;
use crate::types::NanoTS;

fn store_boards(numbers: impl Iterator<Item = i32>) {
    let summaries: Vec<_> = numbers
        .map(|number| BoardSummary {
            bboard_id: format!("{number}_test{number}").as_str().into(),
            brdname: format!("test{number}"),
            bid: Bid(number),
            ..Default::default()
        })
        .collect();
    block_on(update_board_summaries(
        &summaries,
        NanoTS(1234567890000000000),
    ))
    .unwrap();
}

#[test]
fn test_get_board_id_by_bid() {
    let t = go_test!("TestGetBoardIDByBid");
    let _state = setup_test();
    store_boards(1..=1);

    t.run_async("", async {
        let got = get_board_id_by_pttbid(Bid(1)).await;
        assert_eq!(got, Ok("1_test1".into()));
    });
}

#[test]
fn test_get_board_id() {
    let t = go_test!("TestGetBoardID");
    let _state = setup_test();
    store_boards(1..=1);

    t.run_async("", async {
        assert_eq!(get_board_id("test1").await, Ok("1_test1".into()));
    });
}

#[test]
fn test_get_board_ids() {
    let t = go_test!("TestGetBoardIDs");
    let _state = setup_test();
    store_boards(1..=5);

    let boards = [
        ("1_test1", "test1"),
        ("2_test2", "test2"),
        ("3_test3", "test3"),
        ("4_test4", "test4"),
        ("5_test5", "test5"),
    ];
    let boards = boards.map(|(bboard_id, brdname)| BoardID {
        bboard_id: bboard_id.into(),
        brdname: brdname.into(),
    });
    let cases = [
        ("", 100, &boards[..]),
        ("", 3, &boards[..3]),
        ("test3", 2, &boards[2..4]),
        ("test4", 3, &boards[3..]),
    ];
    for (start_brdname, limit, expected) in cases {
        t.run_async("", async {
            let got = get_board_ids(start_brdname, false, limit, false).await;
            assert_eq!(got, Ok(Slice::from(expected.to_vec())));
        });
    }
}
