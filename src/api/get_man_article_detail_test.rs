use axum::http::Method;
use axum::routing::get;

use super::articles_testinit::*;
use super::testinit::{TestRequest, setup_test};
use super::*;
use crate::schema::{
    MAN_ARTICLE_C, ManArticle, ManArticleDetailSummary, get_man_article_detail_summary,
};
use crate::testutil::block_on;
use crate::types::{NanoTS, Time8};
use crate::{bson_m, go_test};

fn path() -> GetManArticleDetailPath {
    GetManArticleDetailPath {
        fboard_id: "WhoAmI".into(),
        farticle_id: "M.1608386280.A.BC9".into(),
    }
}

#[test]
fn test_get_man_article_detail() {
    let t = go_test!("TestGetManArticleDetail");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_man_articles().await;
    });
    let want = GetManArticleDetailResult {
        bboard_id: "WhoAmI".into(),
        article_id: "M.1608386280.A.BC9".into(),
        create_time: Time8(1608386280),
        mtime: Time8(1608386280),
        title: "[心得] 測試一下特殊字～".into(),
        content: man_content(),
        token_user: "SYSOP".into(),
        ..Default::default()
    };
    let want_summary = ManArticleDetailSummary {
        bboard_id: WHO_AM_I.into(),
        article_id: "M.1608386280.A.BC9".into(),
        content_md5: "1slmiNd1Hf0Pb5oaFzKYHw".into(),
        create_time: NanoTS(1608386280000000000),
        mtime: NanoTS(1608386280000000000),
        title: "[心得] 測試一下特殊字～".into(),
        idx: 1,
        content_mtime: NanoTS(1608386280000000000),
        ..Default::default()
    };
    t.run_async("", async {
        let (user, c) = (login_user("SYSOP"), Context::default());
        let got = get_man_article_detail("testIP", &user, &NoParams {}, &path(), &c).await;
        assert_eq!(got, Ok(want));

        let article_id = "M.1608386280.A.BC9".into();
        let summary = get_man_article_detail_summary(&WHO_AM_I.into(), &article_id).await;
        let got = ManArticleDetailSummary {
            content_id: Default::default(),
            content_update_nano_ts: NanoTS(0),
            update_nano_ts: NanoTS(0),
            ..summary.unwrap().unwrap()
        };
        assert_eq!(got, want_summary);
    });
}

#[test]
fn test_get_man_article_detail_board_not_readable() {
    let _t = go_test!("TestGetManArticleDetail_boardNotReadable");
    let _state = setup_test();
    block_on(async {
        store_over18_and_normal_boards().await;
        store_man_articles().await;

        let (user, c) = (minor("chhsiao123"), Context::default());
        let got = get_man_article_detail(REMOTE_ADDR, &user, &NoParams {}, &path(), &c).await;
        let refused = got.unwrap_err();
        assert_eq!(refused.status_code, 403);
        assert!(refused.error.is_some());

        let path = GetManArticleBlocksPath {
            fboard_id: "WhoAmI".into(),
            farticle_id: "M.1608386280.A.BC9".into(),
        };
        let params = GetManArticleBlocksParams::new();
        let got = get_man_article_blocks(REMOTE_ADDR, &user, &params, &path, &c).await;
        let refused = got.unwrap_err();
        assert_eq!(refused.status_code, 403);
        assert!(refused.error.is_some());
    });
}

#[test]
fn an_article_id_may_start_with_a_slash() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        for (article_id, title) in [("/lead", "with a slash"), ("lead", "without a slash")] {
            let article = ManArticle {
                bboard_id: WHO_AM_I.into(),
                article_id: article_id.into(),
                title: title.into(),
                content_update_nano_ts: NanoTS(1),
                ..Default::default()
            };
            let query = bson_m! { "aid" => article_id.to_string() };
            MAN_ARTICLE_C.get().update(&query, &article).await.unwrap();
        }
        for (target, title) in [
            ("/board/WhoAmI/manual//lead", "with a slash"),
            ("/board/WhoAmI/manual/lead", "without a slash"),
        ] {
            let request = TestRequest::new(Method::GET, target);
            let handler = get(get_man_article_detail_wrapper);
            let response = request.send(GET_MAN_ARTICLE_R, handler).await;
            assert_eq!(response.status, 200, "{target} {}", response.body);
            let got: GetManArticleDetailResult = response.json();
            assert_eq!(got.title, title, "{target}");
        }
    });
}
