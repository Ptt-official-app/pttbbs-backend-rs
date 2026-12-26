use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::BBoardID;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_find_user_boards() {
    let t = go_test!("TestFindUserBoards");
    let _state = setup_test();

    let board_ids = ["testboard0", "testboard1", "testboard2"].map(BBoardID::from);
    let read_boards = board_ids.clone().map(|bboard_id| UserReadBoard {
        user_id: "testuser0".into(),
        bboard_id,
        read_update_nano_ts: NanoTS(1234567890000000000),
    });
    block_on(update_user_read_boards(
        &read_boards,
        NanoTS(1234567890000000000),
    ))
    .unwrap();

    let expected = board_ids.clone().map(|bboard_id| UserBoard {
        user_id: "testuser0".into(),
        bboard_id,
        read_update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    });
    t.run_async("", async {
        let got = find_user_boards(&"testuser0".into(), &Slice::from(board_ids.to_vec())).await;
        assert_eq!(got, Ok(Slice::from(expected.to_vec())));
    });
}
