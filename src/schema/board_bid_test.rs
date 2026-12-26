use super::board_summary_test::general_board_summaries;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::pttbbs::ptttype::{BSORT_BY_CLASS, BSORT_BY_NAME, Bid};
use crate::testutil::block_on;
use crate::types::now_nano_ts;

#[test]
fn test_get_board_bids_by_cls_id() {
    let t = go_test!("TestGetBoardBidsByClsID");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts();
    let summaries = block_on(general_board_summaries(update_nano_ts));
    block_on(update_board_summaries(&summaries, update_nano_ts)).unwrap();

    let expected = [
        BoardBid {
            bid: Bid(1),
            idx_by_name: "test1".into(),
            idx_by_class: "tPq41Q@test1".into(),
        },
        BoardBid {
            bid: Bid(2),
            idx_by_name: "test2".into(),
            idx_by_class: "tPq41Q@test2".into(),
        },
    ];
    let cases = [
        ("", true, BSORT_BY_CLASS, &expected[..]),
        ("test1", true, BSORT_BY_NAME, &expected[..]),
        ("test1", false, BSORT_BY_NAME, &expected[..1]),
    ];
    for (start_idx, is_asc, sort_by, expected) in cases {
        t.run_async("", async {
            let got = get_board_bids_by_cls_id(Bid(3), start_idx, is_asc, 100, sort_by).await;
            assert_eq!(&*got.unwrap(), expected);
        });
    }
}
