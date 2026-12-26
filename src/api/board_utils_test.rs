use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::bbs;
use crate::pttbbs::ptttype::Bid;
use crate::schema::BoardSummary;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::NanoTS;

/// The board `WhoAmI`, as go-pttbbs answers it and as it is stored.
fn deserialize_who_am_i() -> Slice<BoardSummary> {
    let who_am_i: Option<bbs::BoardSummary> = api_var("testBoardSummaryWhoAmI_b");
    let ts = NanoTS(1234567890000000000);
    let boards = [who_am_i];
    let user_id = "SYSOP".into();
    let deserialized = deserialize_user_boards_and_update_db(&user_id, &boards, ts);
    block_on(deserialized).unwrap().0
}

#[test]
fn test_bid_to_board_id() {
    let t = go_test!("Test_bidToBoardID");
    let _state = setup_test();
    deserialize_who_am_i();
    t.run_async("", async {
        let got = bid_to_board_id(Bid(10)).await.unwrap();
        assert_eq!(got.0, "10_WhoAmI");
    });
}

#[test]
fn test_is_board_summaries_valid_user() {
    let t = go_test!("Test_isBoardSummariesValidUser");
    let _state = setup_test();
    let board_summaries = deserialize_who_am_i();
    assert_eq!(board_summaries.len(), 1);
    t.run("", || {
        let got = is_board_summaries_valid_user(board_summaries.clone(), &"SYSOP".into());
        assert_eq!(got.unwrap(), board_summaries);
    });
}
