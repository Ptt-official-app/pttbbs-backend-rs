use super::articles_testinit::*;
use super::testinit::{deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::go_test;
use crate::pttbbs::ptttype::{BRD_HIDE, Bid};
use crate::schema::{BoardSummary, update_board_summaries};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{NanoTS, now_nano_ts};

#[test]
fn test_load_class_boards_no_perm() {
    let _t = go_test!("TestLoadClassBoards_noPerm");
    let _state = setup_test();
    let got = block_on(async {
        let chhsiao123 = api_var("testUserChhsiao123_b");
        let update_nano_ts = NanoTS(123456891000000000);
        deserialize_user_detail_and_update_db_for_test(&chhsiao123, update_nano_ts).await;
        let hidden_class = BoardSummary {
            bboard_id: "3_hidden".into(),
            brdname: "hidden".into(),
            brd_attr: BRD_HIDE,
            bid: Bid(3),
            idx_by_name: "hidden".into(),
            idx_by_class: "hidden".into(),
            ..Default::default()
        };
        update_board_summaries(&[hidden_class], now_nano_ts())
            .await
            .unwrap();

        let user = UserInfo::new("chhsiao123".into(), false);
        let params = LoadClassBoardsParams::new();
        let path = LoadClassBoardsPath { cls_id: Bid(3) };
        load_class_boards("localhost", &user, &params, &path, &Context::default()).await
    });
    assert_eq!(got, Err(Failure::new(403, ERR_PERM_BOARD_READ_HIDDEN)));
}

#[test]
fn test_load_article_comments_no_perm() {
    let _t = go_test!("TestLoadArticleComments_noPerm");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        mark_article_deleted(WHO_AM_I, "1VrooM21").await;

        let (user, c) = (minor("SYSOP"), Context::default());
        let path = LoadArticleCommentsPath {
            fboard_id: "WhoAmI".into(),
            farticle_id: "M.1607937174.A.081".into(),
        };
        let params = LoadArticleCommentsParams::new();
        let got = load_article_comments(REMOTE_ADDR, &user, &params, &path, &c).await;
        assert_eq!(got, Err(Failure::new(403, ERR_NO_ARTICLE)));
    });
}

#[test]
fn test_get_man_article_detail_no_article() {
    let _t = go_test!("TestGetManArticleDetail_noArticle");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        let (user, c) = (minor("SYSOP"), Context::default());
        let path = GetManArticleDetailPath {
            fboard_id: "WhoAmI".into(),
            farticle_id: "M.1608386280.A.BC9".into(),
        };
        let got = get_man_article_detail(REMOTE_ADDR, &user, &NoParams {}, &path, &c).await;
        assert_eq!(got, Err(Failure::new(500, ERR_NO_ARTICLE)));
    });
}
