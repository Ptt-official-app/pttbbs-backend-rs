use super::load_general_boards::load_general_boards_page;
use super::testinit::*;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::ptttype::Bid;
use crate::schema::{BoardDetail, DEFAULT_POST_TYPE, get_board_summary};
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_load_general_boards() {
    let t = go_test!("Test_loadGeneralBoards");
    let _state = setup_test();

    let expected = [
        BoardDetail {
            bboard_id: "1_test1".into(),
            brdname: "test1".into(),
            title: "測試1".into(),
            board_type: "◎".into(),
            category: "測試".into(),
            n_user: 100,
            bms: vec!["okcool".into(), "teemo".into()].into(),
            total: 123,

            post_type: DEFAULT_POST_TYPE.map(String::from).into_iter().collect(),

            last_post_time: NanoTS(1234567890000000000),
            gid: Bid(3),
            bid: Bid(1),
            idx_by_name: "test1".into(),
            idx_by_class: "tPq41Q@test1".into(),
            ..Default::default()
        },
        BoardDetail {
            bboard_id: "2_test2".into(),
            brdname: "test2".into(),
            title: "測試2".into(),
            board_type: "◎".into(),
            category: "測試".into(),
            n_user: 101,
            bms: vec!["okcool2".into(), "teemo2".into()].into(),
            total: 124,

            post_type: Slice::from(vec!["測試".into(), "◎".into(), "".into()]),

            last_post_time: NanoTS(1300000000000000000),
            gid: Bid(3),
            bid: Bid(2),
            idx_by_name: "test2".into(),
            idx_by_class: "tPq41Q@test2".into(),
            ..Default::default()
        },
    ];
    t.run_async("", async {
        let (mut got, next_idx) = load_general_boards_page("").await.unwrap();
        for each in got.iter_mut() {
            each.update_nano_ts = NanoTS(0);
        }
        assert_eq!(got[..], expected);
        assert_eq!(next_idx, "test3");
    });
}

#[test]
fn test_load_general_boards_stores_boards_of_every_page() {
    let _t = go_test!("TestLoadGeneralBoards_storesBoardsOfEveryPage");
    let _state = setup_test();
    block_on(async {
        load_general_boards().await.unwrap();

        for board_id in ["1_test1", "2_test2", "3_test3"] {
            let board = get_board_summary(&board_id.into()).await.unwrap();
            assert!(board.is_some(), "{board_id}");
        }
        let last_page_board = get_board_summary(&"3_test3".into()).await.unwrap().unwrap();
        assert_eq!(last_page_board.title, "測試3");
        assert_eq!(last_page_board.n_user, 102);
    });
}
