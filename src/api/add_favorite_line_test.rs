use super::testinit::setup_test;
use super::*;
use crate::apitypes::BoardSummary;
use crate::go_test;
use crate::pttbbs::ptttype::NBRD_LINE;

#[test]
fn test_add_favorite_line() {
    let t = go_test!("TestAddFavoriteLine");
    let _state = setup_test();
    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = AddFavoriteLineParams::default();
        let path = AddFavoriteLinePath {
            user_id: "SYSOP".into(),
        };
        let got = add_favorite_line("", &user, &params, &path, &Context::default()).await;
        let want = BoardSummary {
            stat_attr: NBRD_LINE,
            idx: "6".into(),
            bms: Vec::new().into(),

            token_user: "SYSOP".into(),
            ..Default::default()
        };
        assert_eq!(got, Ok(Some(want)));
    });
}
