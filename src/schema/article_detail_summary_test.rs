use super::article_content_info_test::content_info;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::NanoTS;

const UPDATE_NANO_TS: NanoTS = NanoTS(1234567890000000000);

fn summary0() -> ArticleSummary {
    ArticleSummary {
        bboard_id: "board0".into(),
        article_id: "article0".into(),
        board_article_id: "board0:article0".into(),
        create_time: NanoTS(1234567890000000000),
        mtime: NanoTS(1234567889000000000),
        recommend: 8,
        owner: "okcool".into(),
        title: "然後呢？～".into(),
        money: 3,
        class: "問題".into(),
        update_nano_ts: UPDATE_NANO_TS,
        ..Default::default()
    }
}

fn expected0() -> ArticleDetailSummary {
    ArticleDetailSummary {
        bboard_id: "board0".into(),
        article_id: "article0".into(),
        board_article_id: "board0:article0".into(),
        create_time: NanoTS(1234567890000000000),
        mtime: NanoTS(1234567889000000000),
        recommend: 8,
        owner: "okcool".into(),
        title: "然後呢？～".into(),
        money: 3,
        class: "問題".into(),
        update_nano_ts: UPDATE_NANO_TS,
        content_md5: "testmd5".into(),
        content_update_nano_ts: NanoTS(1234567890000000000),
        ip: "127.0.0.1".into(),
        host: "localhost".into(),
        bbs: "ptt".into(),
        ..Default::default()
    }
}

async fn store(summary: ArticleSummary, content_update_nano_ts: i64) {
    let md5 = "testmd5";
    let info = content_info(md5, "127.0.0.1", "localhost", "ptt", content_update_nano_ts);
    let (board, article) = (summary.bboard_id.clone(), summary.article_id.clone());
    update_article_summaries(&[summary], UPDATE_NANO_TS)
        .await
        .unwrap();
    update_article_content_info(&board, &article, &info)
        .await
        .unwrap();
}

#[test]
fn test_get_article_detail_summary() {
    let t = go_test!("TestGetArticleDetailSummary");
    let _state = setup_test();
    block_on(store(summary0(), 1234567890000000000));

    for (board_id, expected) in [("board0", Some(expected0())), ("board1", None)] {
        t.run_async("", async {
            let got = get_article_detail_summary(&board_id.into(), &"article0".into()).await;
            assert_eq!(got, Ok(expected));
        });
    }
}

#[test]
fn test_get_article_detail_summaries() {
    let t = go_test!("TestGetArticleDetailSummaries");
    let _state = setup_test();

    let summary0 = ArticleSummary {
        idx: "1234567890@article0".into(),
        ..summary0()
    };
    let summary1 = ArticleSummary {
        bboard_id: "board0".into(),
        article_id: "article1".into(),
        board_article_id: "board0:article1".into(),
        create_time: NanoTS(1234567891000000000),
        mtime: NanoTS(1234567892000000000),
        recommend: 5,
        owner: "okcool2".into(),
        title: "然後呢？～2".into(),
        money: 6,
        class: "test".into(),
        update_nano_ts: UPDATE_NANO_TS,
        idx: "1234567891@article1".into(),
        ..Default::default()
    };
    block_on(async {
        store(summary0, 1234567890000000000).await;
        store(summary1, 1234567893000000000).await;
    });

    let expected0 = ArticleDetailSummary {
        idx: "1234567890@article0".into(),
        ..expected0()
    };
    let expected1 = ArticleDetailSummary {
        bboard_id: "board0".into(),
        article_id: "article1".into(),
        board_article_id: "board0:article1".into(),
        create_time: NanoTS(1234567891000000000),
        mtime: NanoTS(1234567892000000000),
        recommend: 5,
        owner: "okcool2".into(),
        title: "然後呢？～2".into(),
        money: 6,
        class: "test".into(),
        content_update_nano_ts: NanoTS(1234567893000000000),
        idx: "1234567891@article1".into(),
        ..expected0.clone()
    };
    let cases = [
        ("", vec![expected0, expected1.clone()]),
        ("1234567891@article1", vec![expected1]),
    ];
    for (start_idx, expected) in cases {
        t.run_async("", async {
            let board = "board0".into();
            let got = get_article_detail_summaries(&board, start_idx, false, 100, false).await;
            assert_eq!(got, Ok(expected.into()));
        });
    }
}
