use super::testinit::*;
use super::*;
use crate::go_test;
use crate::pttbbs::ptttype::BRD_GROUPBOARD;
use crate::schema::get_board_summary;
use crate::testutil::block_on;

/// Its table is empty in Go.
#[test]
fn test_load_full_class_boards() {
    let _t = go_test!("TestLoadFullClassBoards");
    let _state = setup_test();
}

#[test]
fn test_load_full_class_boards_stores_class_boards() {
    let _t = go_test!("TestLoadFullClassBoards_storesClassBoards");
    let _state = setup_test();
    block_on(async {
        load_full_class_boards().await.unwrap();

        let board = get_board_summary(&"3_3..........".into()).await.unwrap();
        let board = board.expect("the board is stored");
        assert_eq!(board.brdname, "3..........");
        assert!(board.brd_attr.has_perm(BRD_GROUPBOARD));
        assert_eq!(board.title, "市民廣場     報告  站長  ㄜ！");
    });
}
