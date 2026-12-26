use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::apitypes::FBoardID;
use crate::db::ERR_NO_DOCUMENTS;
use crate::go_test;
use crate::gocompat::error::Error;
use crate::pttbbs::ptttype::Bid;
use crate::schema::ERR_INVALID_PTT_BID;
use crate::testutil::block_on;
use crate::types::IS_ALL_GUEST;

#[test]
fn test_board_id_err_to_status_code() {
    let _t = go_test!("Test_boardIDErrToStatusCode");
    for (err, want) in [
        (ERR_NO_DOCUMENTS, 404),
        (ERR_BOARD_NOT_POPULAR, 403),
        (ERR_INVALID_PTT_BID, 400),
        (Error::new("db down"), 500),
    ] {
        assert_eq!(board_id_err_to_status_code(&err), want, "err: {err}");
    }
}

#[test]
fn test_board_id_status_code_no_board() {
    let _t = go_test!("TestBoardIDStatusCode_noBoard");
    let _state = setup_test();
    block_on(async {
        store_users().await;
        let (user, c) = (minor("SYSOP"), Context::default());
        let fboard_id = FBoardID::from("NoSuchBoard");
        let no_board = Some(Failure::new(404, ERR_NO_DOCUMENTS));

        let path = LoadBottomArticlesPath {
            fboard_id: fboard_id.clone(),
        };
        let got = load_bottom_articles(REMOTE_ADDR, &user, &NoParams {}, &path, &c).await;
        assert_eq!(got.err(), no_board);

        let (params, path) = (
            LoadGeneralArticlesParams::new(),
            LoadGeneralArticlesPath { fboard_id },
        );
        let got = load_general_articles(REMOTE_ADDR, &user, &params, &path, &c).await;
        assert_eq!(got.err(), no_board);

        let (params, path) = (
            LoadClassBoardsParams::new(),
            LoadClassBoardsPath { cls_id: Bid(9999) },
        );
        let got = load_class_boards(REMOTE_ADDR, &user, &params, &path, &c).await;
        assert_eq!(got.err(), no_board);
    });
}

#[test]
fn test_board_id_status_code_not_popular() {
    let _t = go_test!("TestBoardIDStatusCode_notPopular");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        IS_ALL_GUEST.set(true);
        let (user, c) = (minor("SYSOP"), Context::default());
        let path = LoadBottomArticlesPath {
            fboard_id: "WhoAmI".into(),
        };
        let got = load_bottom_articles(REMOTE_ADDR, &user, &NoParams {}, &path, &c).await;
        IS_ALL_GUEST.reset();
        assert_eq!(got, Err(Failure::new(403, ERR_BOARD_NOT_POPULAR)));
    });
}
