use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;

#[test]
fn test_delete_favorite() {
    let t = go_test!("TestDeleteFavorite");
    let _state = setup_test();
    let user = UserInfo::new("SYSOP".into(), true);
    let c = Context::default();
    let params = LoadGeneralBoardsParams {
        max: DEFAULT_MAX_LIST,
        ..Default::default()
    };
    block_on(load_general_boards_by_class(
        "localhost",
        &user,
        &params,
        &c,
    ))
    .unwrap();

    t.run_async("", async {
        let params = DeleteFavoriteParams {
            idx: "0".into(),
            ..Default::default()
        };
        let path = DeleteFavoritePath {
            user_id: "SYSOP".into(),
        };
        let got = delete_favorite("localhost", &user, &params, &path, &c).await;
        let want = DeleteFavoriteResult {
            success: true,
            token_user: "SYSOP".into(),
        };
        assert_eq!(got, Ok(want));
    });
}
