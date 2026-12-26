use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::testutil::fixture;
use crate::types::{NanoTS, Rune};

pub(super) fn content_info(
    md5: &str,
    ip: &str,
    host: &str,
    bbs: &str,
    update_nano_ts: i64,
) -> ArticleContentInfo {
    ArticleContentInfo {
        content_md5: md5.into(),
        ip: ip.into(),
        host: host.into(),
        bbs: bbs.into(),
        content_update_nano_ts: NanoTS(update_nano_ts),
        ..Default::default()
    }
}

/// Creates `article0` on `board0`, which only has a content.
pub(super) async fn store_content_info() {
    let info = content_info(
        "test1",
        "127.0.0.1",
        "localhost",
        "ptt",
        1234567890000000000,
    );
    update_article_content_info(&"board0".into(), &"article0".into(), &info)
        .await
        .unwrap();
}

/// `testContent11Utf8` in two blocks.
pub(super) fn content_blocks() -> [ContentBlock; 2] {
    let content: Slice<Slice<Option<Rune>>> = fixture::schema_var("testContent11Utf8");
    let block = |idx, lines: std::ops::Range<usize>| ContentBlock {
        bboard_id: "boardID0".into(),
        article_id: "articleID0".into(),
        content_id: "ESIQ9HaNtAA:IKCj3KzpwP5pcJxOAPNDNQ".into(),
        idx,
        content: content[lines].to_vec().into(),
        update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    };
    [block(0, 0..50), block(1, 50..content.len())]
}

#[test]
fn test_update_article_content_info() {
    let t = go_test!("TestUpdateArticleContentInfo");
    let _state = setup_test();

    let first = content_info(
        "test1",
        "127.0.0.1",
        "localhost",
        "ptt",
        1234567890000000000,
    );
    let older = content_info(
        "test2",
        "127.0.0.2",
        "localhost2",
        "ptt2",
        1234567880000000000,
    );
    let newer = content_info(
        "test3",
        "127.0.0.2",
        "localhost3",
        "ptt2",
        1234567890000000001,
    );
    let cases = [
        ("article0", &first, Ok(()), &first),
        ("article0", &older, Err(ERR_NO_MATCH), &first),
        ("article0", &newer, Ok(()), &newer),
        ("article1", &newer, Ok(()), &newer),
    ];
    for (article_id, content_info, result, expected) in cases {
        t.run_async("", async {
            let (board, article) = ("board0".into(), article_id.into());
            let got = update_article_content_info(&board, &article, content_info).await;
            assert_eq!(got, result);
            let got = get_article_content_info(&board, &article, true).await;
            assert_eq!(got.unwrap().as_ref(), Some(expected));
        });
    }
}

#[test]
fn test_get_article_content_info() {
    let t = go_test!("TestGetArticleContentInfo");
    let _state = setup_test();

    t.run_async("", async {
        let (board, article) = ("test-non-exists".into(), "test-article0".into());
        let got = get_article_content_info(&board, &article, true).await;
        assert_eq!(got, Ok(None));
    });

    t.run_async("with content-blocks", async {
        let info = ArticleContentInfo {
            content_md5: "IKCj3KzpwP5pcJxOAPNDNQ".into(),
            content_id: "ESIQ9HaNtAA:IKCj3KzpwP5pcJxOAPNDNQ".into(),
            ip: "127.0.0.2".into(),
            host: "localhost3".into(),
            bbs: "ptt2".into(),
            content_update_nano_ts: NanoTS(1234567890000000001),
            ..Default::default()
        };
        let (board, article) = ("boardID0".into(), "articleID0".into());
        update_article_content_info(&board, &article, &info)
            .await
            .unwrap();
        update_content_blocks(&content_blocks(), NanoTS(1234567890000000000))
            .await
            .unwrap();

        let expected = ArticleContentInfo {
            content: fixture::schema_var("testContent11Utf8"),
            ..info.clone()
        };
        let got = get_article_content_info(&board, &article, true).await;
        assert_eq!(got, Ok(Some(expected)));
        let without_content = get_article_content_info(&board, &article, false).await;
        assert_eq!(without_content, Ok(Some(info)));
    });
}
