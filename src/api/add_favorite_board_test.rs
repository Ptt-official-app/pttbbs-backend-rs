use super::testinit::{deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::apitypes::BoardSummary;
use crate::go_test;
use crate::pttbbs::ptttype::{Bid, NBRD_FAV};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::NanoTS;

#[test]
fn test_add_favorite_board() {
    let t = go_test!("TestAddFavoriteBoard");
    let _state = setup_test();
    let user = UserInfo::new("SYSOP".into(), true);
    let c = Context::default();
    block_on(async {
        let sysop = api_var("testUserSYSOP_b");
        let update_nano_ts = NanoTS(123456890000000000);
        deserialize_user_detail_and_update_db_for_test(&sysop, update_nano_ts).await;
        let boards = [api_var("testBoardSummaryWhoAmI_b")];
        deserialize_user_boards_and_update_db(&user.user_id, &boards, update_nano_ts)
            .await
            .unwrap();
        let params = LoadGeneralBoardsParams {
            start_idx: "vFSt-Q@WhoAmI".into(),
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        };
        load_general_boards_by_class("localhost", &user, &params, &c)
            .await
            .unwrap();
    });

    let who_am_i = |idx: &str| BoardSummary {
        fboard_id: "WhoAmI".into(),
        brdname: "WhoAmI".into(),
        title: "呵呵，猜猜我是誰！".into(),
        board_type: "◎".into(),
        category: "嘰哩".into(),
        bms: Vec::new().into(),

        stat_attr: NBRD_FAV,
        idx: idx.into(),
        gid: Bid(5),
        bid: Bid(10),

        url: "/board/WhoAmI/articles".into(),

        token_user: "SYSOP".into(),
        ..Default::default()
    };
    for (level_idx, idx) in [("", "6"), ("", "6"), (":1", "1"), (":1", "1")] {
        t.run_async("", async {
            let params = AddFavoriteBoardParams {
                level_idx: level_idx.into(),
                fboard_id: "WhoAmI".into(),
            };
            let path = AddFavoriteBoardPath {
                user_id: "SYSOP".into(),
            };
            let got = add_favorite_board("localhost", &user, &params, &path, &c).await;
            assert_eq!(got, Ok(Some(who_am_i(idx))));
        });
    }
}
