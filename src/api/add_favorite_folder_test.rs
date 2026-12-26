use super::testinit::setup_test;
use super::*;
use crate::apitypes::BoardSummary;
use crate::go_test;
use crate::pttbbs::ptttype::NBRD_FOLDER;

#[test]
fn test_add_favorite_folder() {
    let t = go_test!("TestAddFavoriteFolder");
    let _state = setup_test();
    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = AddFavoriteFolderParams::default();
        let path = AddFavoriteFolderPath {
            user_id: "SYSOP".into(),
        };
        let got = add_favorite_folder("", &user, &params, &path, &Context::default()).await;
        let want = BoardSummary {
            title: "新的目錄".into(),
            stat_attr: NBRD_FOLDER,
            level_idx: ":6".into(),
            idx: "6".into(),
            url: "/user/SYSOP/favorites?level_idx=:6".into(),
            bms: Vec::new().into(),

            token_user: "SYSOP".into(),
            ..Default::default()
        };
        assert_eq!(got, Ok(Some(want)));
    });
}
