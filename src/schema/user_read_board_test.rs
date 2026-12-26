use super::testinit::setup_test;
use super::*;
use crate::bson_m;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::BBoardID;
use crate::testutil::block_on;
use crate::types::NanoTS;

const NANO_TS: NanoTS = NanoTS(1234567890000000000);

fn read_board(bboard_id: &str) -> UserReadBoard {
    UserReadBoard {
        user_id: "testuser0".into(),
        bboard_id: bboard_id.into(),
        read_update_nano_ts: NANO_TS,
    }
}

async fn find(board_ids: &[&str]) -> Slice<UserReadBoard> {
    let board_ids: Slice<BBoardID> = board_ids.iter().map(|id| BBoardID::from(*id)).collect();
    let user_id = "testuser0".into();
    find_user_read_boards(&user_id, &board_ids).await.unwrap()
}

#[test]
fn test_update_user_read_board() {
    let t = go_test!("TestUpdateUserReadBoard");
    let _state = setup_test();

    let board = read_board("testboard0");
    for _ in 0..2 {
        t.run_async("", async {
            assert_eq!(update_user_read_board(&board).await, Ok(()));
            let query = bson_m! {
                USER_BOARD_USER_ID_B => board.user_id,
                USER_BOARD_BBOARD_ID_B => board.bboard_id,
            };
            let got: UserReadBoard = USER_BOARD_C.get().find_one(&query, None).await.unwrap();
            assert_eq!(got, board);
        });
    }
}

#[test]
fn test_update_user_read_boards() {
    let t = go_test!("TestUpdateUserReadBoards");
    let _state = setup_test();

    let board_ids0 = ["testboard0", "testboard1", "testboard2"];
    let board_ids1 = ["testboard2", "testboard3"];
    for board_ids in [&board_ids0[..], &board_ids0, &board_ids1] {
        t.run_async("", async {
            let boards: Vec<_> = board_ids.iter().map(|id| read_board(id)).collect();
            assert_eq!(update_user_read_boards(&boards, NANO_TS).await, Ok(()));

            let mut got = find(board_ids).await;
            got.sort_by(|a, b| a.bboard_id.cmp(&b.bboard_id));
            assert_eq!(*got, boards);
        });
    }
}

#[test]
fn test_find_user_read_boards() {
    let t = go_test!("TestFindUserReadBoards");
    let _state = setup_test();

    let board_ids = ["testboard0", "testboard1", "testboard2"];
    let boards = board_ids.map(read_board);
    block_on(update_user_read_boards(&boards, NANO_TS)).unwrap();
    t.run_async("", async {
        assert_eq!(*find(&board_ids).await, boards);
    });
}
