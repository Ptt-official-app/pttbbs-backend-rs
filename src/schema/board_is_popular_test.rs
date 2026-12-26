use super::board_summary_test::{board_summary1, board_summary2};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

#[test]
fn test_get_board_is_popular() {
    let t = go_test!("TestGetBoardIsPopular");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts();
    let summaries = [
        BoardSummary {
            is_over18_update_nano_ts: NanoTS(0),
            ..board_summary1(update_nano_ts)
        },
        BoardSummary {
            is_over18_update_nano_ts: NanoTS(0),
            is_popular: true,
            ..board_summary2(update_nano_ts)
        },
    ];
    block_on(update_board_summaries(&summaries, update_nano_ts)).unwrap();

    for (board_id, is_popular) in [("1_test1", false), ("2_test2", true)] {
        t.run_async("", async {
            let expected = BoardIsPopular {
                bboard_id: board_id.into(),
                is_popular,
            };
            assert_eq!(get_board_is_popular(&board_id.into()).await, Ok(expected));
        });
    }
}
