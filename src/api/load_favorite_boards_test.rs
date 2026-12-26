use super::load_general_boards_test::INVALID_LIMITS;
use super::testinit::{TEST_IP, setup_test};
use super::*;
use crate::apitypes::BoardSummary;
use crate::go_test;
use crate::pttbbs::ptttype::{Bid, NBRD_BOARD, NBRD_FOLDER, NBRD_LINE};
use crate::testutil::block_on;
use crate::types::Time8;

/// `testFavoriteBoards0_c`: the favorites of the mock.
fn favorite_boards() -> [BoardSummary; 6] {
    let line = |idx: &str| BoardSummary {
        stat_attr: NBRD_LINE,
        idx: idx.into(),
        bms: Vec::new().into(),
        ..Default::default()
    };
    let folder = |idx: &str| BoardSummary {
        title: "新的目錄".into(),
        stat_attr: NBRD_FOLDER,
        level_idx: format!(":{idx}").as_str().into(),
        idx: idx.into(),
        url: format!("/user/SYSOP/favorites?level_idx=:{idx}"),
        bms: Vec::new().into(),
        ..Default::default()
    };
    let test9 = BoardSummary {
        fboard_id: "test9".into(),
        brdname: "test9".into(),
        title: "測試9".into(),
        board_type: "◎".into(),
        category: "測試".into(),
        n_user: 100,
        bms: vec!["okcool".into(), "teemo".into()].into(),
        total: 123,

        last_post_time: Time8(1234567890),
        stat_attr: NBRD_BOARD,
        idx: "3".into(),
        gid: Bid(3),
        bid: Bid(9),
        fav: true,

        url: "/board/test9/articles".into(),
        ..Default::default()
    };
    let test8 = BoardSummary {
        fboard_id: "test8".into(),
        brdname: "test8".into(),
        title: "測試8".into(),
        n_user: 101,
        bms: vec!["okcool2".into(), "teemo2".into()].into(),
        total: 124,

        last_post_time: Time8(1300000000),
        idx: "5".into(),
        bid: Bid(8),

        url: "/board/test8/articles".into(),
        ..test9.clone()
    };
    [line("0"), folder("1"), line("2"), test9, folder("4"), test8]
}

#[test]
fn test_load_favorite_boards() {
    let t = go_test!("TestLoadFavoriteBoards");
    let _state = setup_test();
    let boards = favorite_boards().map(Some);

    let from = |start_idx: &str, ascending| LoadFavoriteBoardsParams {
        start_idx: start_idx.into(),
        max: 2,
        ascending,
        ..Default::default()
    };
    let list_and_next_idx = [
        (LoadFavoriteBoardsParams::new(), boards.to_vec(), ""),
        (from("2", true), boards[2..4].to_vec(), "4"),
        (
            from("4", false),
            vec![boards[4].clone(), boards[3].clone()],
            "2",
        ),
    ];
    for (params, list, next_idx) in list_and_next_idx {
        t.run_async("", async {
            let user = UserInfo::new("SYSOP".into(), true);
            let path = LoadFavoriteBoardsPath {
                user_id: "SYSOP".into(),
            };
            let c = Context::default();
            let got = load_favorite_boards(TEST_IP, &user, &params, &path, &c).await;
            let want = LoadFavoriteBoardsResult {
                list: list.into(),
                next_idx: next_idx.into(),
                token_user: "SYSOP".into(),
            };
            assert_eq!(got, Ok(want));
        });
    }
}

#[test]
fn an_invalid_limit_is_refused() {
    let user = UserInfo::new("SYSOP".into(), true);
    let path = LoadFavoriteBoardsPath {
        user_id: "SYSOP".into(),
    };
    for max in INVALID_LIMITS {
        let params = LoadFavoriteBoardsParams {
            max,
            ..Default::default()
        };
        let c = Context::default();
        let got = block_on(load_favorite_boards("localhost", &user, &params, &path, &c));
        assert_eq!(got, Err(Failure::new(400, ERR_INVALID_LIMIT)), "{max}");
    }
}
