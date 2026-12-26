use super::article_utils::simplify_each_runes;
use super::testinit::{deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::schema::{
    ArticleDetailSummary, Comment, delete_articles, get_article_detail_summary, try_lock, unlock,
    update_comments,
};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{
    COLOR_BACKGROUND_BLACK, COLOR_FOREGROUND_CYAN, Color, DEFAULT_COLOR, NanoTS, Rune,
};

const BOARD_ID: &str = "10_WhoAmI";
const ARTICLE_ID: &str = "1VrooM21";

#[test]
fn test_simplify_each_runes() {
    let t = go_test!("Test_simplifyEachRunes");
    let _state = setup_test();
    let cyan = Color {
        foreground: COLOR_FOREGROUND_CYAN,
        background: COLOR_BACKGROUND_BLACK,
        ..Default::default()
    };
    let rune = |utf8: &str, color0| {
        Some(Rune {
            utf8: utf8.into(),
            color0,
            color1: DEFAULT_COLOR,
            ..Default::default()
        })
    };
    let runes = Slice::from(vec![
        rune("這是測試0", DEFAULT_COLOR),
        rune("這是測試1", DEFAULT_COLOR),
        rune("這是測試2", cyan),
    ]);
    t.run("", || {
        let want = Slice::from(vec![
            rune("這是測試0這是測試1", DEFAULT_COLOR),
            rune("這是測試2", cyan),
        ]);
        assert_eq!(simplify_each_runes(runes), want);
    });
}

async fn store_article() {
    let update_nano_ts = NanoTS(123456890000000000);
    let user = api_var("testUserSYSOP_b");
    deserialize_user_detail_and_update_db_for_test(&user, update_nano_ts).await;
    let user_id = "SYSOP".into();
    let boards = [api_var("testBoardSummaryWhoAmI_b")];
    deserialize_user_boards_and_update_db(&user_id, &boards, update_nano_ts)
        .await
        .unwrap();
    let articles = [api_var("testArticleSummary1_b")];
    let update_nano_ts = NanoTS(123456892000000000);
    let board_id = BOARD_ID.into();
    deserialize_user_articles_and_update_db(&user_id, &board_id, &articles, update_nano_ts, false)
        .await
        .unwrap();
}

async fn get_content(is_hash: bool) -> ApiResult<ArticleContent> {
    let (user_id, board_id, article_id) = ("SYSOP".into(), BOARD_ID.into(), ARTICLE_ID.into());
    let c = Context::default();
    try_get_article_content_info(&user_id, &board_id, &article_id, &c, false, is_hash, true).await
}

async fn stored_summary() -> ArticleDetailSummary {
    let (board_id, article_id) = (BOARD_ID.into(), ARTICLE_ID.into());
    let stored = get_article_detail_summary(&board_id, &article_id).await;
    stored.unwrap().unwrap()
}

#[test]
fn test_try_get_article_content_info_returns_stored_content_while_article_is_locked() {
    let _t = go_test!("TestTryGetArticleContentInfo_returnsStoredContentWhileArticleIsLocked");
    let _state = setup_test();
    block_on(async {
        store_article().await;
        // another request is fetching the same article.
        let lock_key = article_lock_key(&BOARD_ID.into(), &ARTICLE_ID.into());
        let lock_token = try_lock(&lock_key, ARTICLE_LOCK_TS_DURATION).await.unwrap();

        let got = get_content(false).await.unwrap();
        assert!(got.info.content.is_empty());
        assert_eq!(got.info.content_md5, "");
        assert_eq!(stored_summary().await.content_md5, "");

        // An edit needs the current content.
        assert_eq!(get_content(true).await.unwrap_err().status_code, 500);
        unlock(&lock_key, &lock_token).await.unwrap();
    });
}

#[test]
fn test_try_get_article_content_info_fetches_content_when_article_is_not_locked() {
    let _t = go_test!("TestTryGetArticleContentInfo_fetchesContentWhenArticleIsNotLocked");
    let _state = setup_test();
    block_on(async {
        store_article().await;

        let got = get_content(false).await.unwrap();
        assert!(!got.info.content.is_empty());
        assert_ne!(got.info.content_md5, "");
        assert_eq!(stored_summary().await.content_md5, got.info.content_md5);

        // The lock is free again.
        let lock_key = article_lock_key(&BOARD_ID.into(), &ARTICLE_ID.into());
        try_lock(&lock_key, ARTICLE_LOCK_TS_DURATION).await.unwrap();
    });
}

async fn store_comment(dbcs: &str) {
    let comment = Comment {
        bboard_id: BOARD_ID.into(),
        article_id: ARTICLE_ID.into(),
        comment_id: "a comment".into(),
        dbcs: dbcs.as_bytes().into(),
        ..Default::default()
    };
    update_comments(&[comment], NanoTS(123456892000000000))
        .await
        .unwrap();
}

#[test]
fn test_try_get_article_content_info_deleted() {
    let _t = go_test!("TestTryGetArticleContentInfo_deleted");
    let _state = setup_test();
    block_on(async {
        store_article().await;
        let (board_id, article_id) = (BOARD_ID.into(), vec![ARTICLE_ID.into()].into());
        delete_articles(&board_id, &article_id, NanoTS(i64::MAX))
            .await
            .unwrap();
        let deleted = Failure::new(404, ERR_ALREADY_DELETED);
        assert_eq!(get_content(false).await, Err(deleted));
    });
}

#[test]
fn an_article_is_not_fetched_again_too_soon() {
    let _state = setup_test();
    block_on(async {
        store_article().await;
        let fetched = get_content(false).await.unwrap();
        assert_ne!(fetched.file_size, 0);

        let again = get_content(false).await.unwrap();
        assert_eq!(again.info.content_md5, fetched.info.content_md5);
        assert_eq!(again.file_size, 0, "it comes from go-pttbbs");

        let for_an_edit = get_content(true).await.unwrap();
        assert_eq!(for_an_edit.file_size, fetched.file_size);
        assert_eq!(for_an_edit.info.content_md5, fetched.info.content_md5);
    });
}

#[test]
fn an_edited_article_has_the_prefix_the_content_the_signature_and_the_comments() {
    let _state = setup_test();
    block_on(async {
        store_comment("first\nsecond").await;
        let line = |utf8: &str| {
            let rune = Rune {
                utf8: utf8.into(),
                color0: DEFAULT_COLOR,
                color1: DEFAULT_COLOR,
                ..Default::default()
            };
            Slice::from(vec![Some(rune)])
        };
        let compiled = edit_article_compile_content(
            &BOARD_ID.into(),
            &ARTICLE_ID.into(),
            &mut [line("content")],
            &mut [line("prefix")],
            &b"--\nsignature".to_vec().into(),
        )
        .await
        .unwrap();
        let lines = compiled
            .iter()
            .map(|line| String::from_utf8(line.to_vec()).unwrap());
        let want = [
            "prefix\r",
            "content\r",
            "--",
            "signature",
            "first",
            "second",
        ];
        assert_eq!(lines.collect::<Vec<_>>(), want);
    });
}

#[test]
fn new_comments_are_written_to_go_pttbbs_and_free_the_lock() {
    let _state = setup_test();
    block_on(async {
        store_article().await;
        let mut old = get_content(true).await.unwrap();
        let (board_id, article_id) = (BOARD_ID.into(), ARTICLE_ID.into());
        let c = Context::default();
        let lock_key = article_lock_key(&board_id, &article_id);

        let lock_token = try_lock(&lock_key, ARTICLE_LOCK_TS_DURATION).await.unwrap();
        let locked = post_update_comments(&board_id, &article_id, &mut old, &c).await;
        assert_eq!(locked.unwrap_err().status_code, 500);
        unlock(&lock_key, &lock_token).await.unwrap();

        post_update_comments(&board_id, &article_id, &mut old, &c)
            .await
            .unwrap();
        assert_ne!(stored_summary().await.content_md5, "");
        try_lock(&lock_key, ARTICLE_LOCK_TS_DURATION).await.unwrap();
    });
}
