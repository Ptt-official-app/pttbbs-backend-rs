use super::testinit::setup_test;
use super::*;
use crate::apitypes::UserBoardInfo;
use crate::go_test;
use crate::pttbbs::ptttype::Bid;
use crate::schema::BoardSummary;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_check_user_fav_board() {
    let t = go_test!("Test_checkUserFavBoard");
    let _state = setup_test();
    let mut user_board_info_map = UserBoardInfoMap::from([
        ("9_test9".into(), UserBoardInfo::default()),
        ("10_WhoAmI".into(), UserBoardInfo::default()),
    ]);
    let board = |bboard_id: &str, brdname: &str, title: &str, gid, bid| BoardSummary {
        bboard_id: bboard_id.into(),
        brdname: brdname.into(),
        title: title.into(),
        last_post_time: NanoTS(1234567890000000000),
        update_nano_ts: NanoTS(1234567890000000000),
        gid: Bid(gid),
        bid: Bid(bid),
        idx_by_name: brdname.into(),
        ..Default::default()
    };
    let board_summaries = [
        board("9_test9", "test9", "測試9", 3, 9),
        board("10_WhoAmI", "WhoAmI", "猜猜我是誰", 5, 10),
    ];
    t.run_async("", async {
        let user_id = "SYSOP".into();
        let c = Context::default();
        check_user_fav_board(&user_id, &mut user_board_info_map, &board_summaries, &c)
            .await
            .unwrap();
        let favorite = UserBoardInfo {
            fav: true,
            ..Default::default()
        };
        assert_eq!(
            user_board_info_map,
            UserBoardInfoMap::from([
                ("9_test9".into(), favorite),
                ("10_WhoAmI".into(), UserBoardInfo::default()),
            ])
        );
    });
}

#[test]
fn test_try_get_user_favorites_core_no_favorites() {
    let _t = go_test!("Test_tryGetUserFavoritesCore_noFavorites");
    let _state = setup_test();
    let c = Context::default();
    let got = block_on(try_get_user_favorites_core(&"NoFavUser".into(), &c));
    assert_eq!(got, Ok((0, NanoTS(0))));
}
