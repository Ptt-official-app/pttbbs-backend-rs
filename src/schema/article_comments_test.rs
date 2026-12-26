use super::article_content_info_test::store_content_info;
use super::testinit::setup_test;
use super::*;
use crate::db;
use crate::go_test;
use crate::gocompat::Slice;
use crate::testutil::{block_on, fixture, mongo_dbname};
use crate::types::NanoTS;

/// An article and its five comments.
async fn store_article_with_comments() {
    let summary = ArticleSummary {
        bboard_id: "test".into(),
        article_id: "test".into(),
        update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    };
    update_article_summaries(&[summary], NanoTS(1234567890000000000))
        .await
        .unwrap();
    let comments: Slice<Comment> = fixture::schema_var("testComments0");
    update_comments(&comments, NanoTS(1334567890000000000))
        .await
        .unwrap();
}

#[test]
fn test_update_article_comments() {
    let t = go_test!("TestUpdateArticleComments");
    let _state = setup_test();

    block_on(store_content_info());

    let article_comments = |board_id: &str, article_id: &str| ArticleComments {
        bboard_id: board_id.into(),
        article_id: article_id.into(),
        comments_update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    };
    let cases = [
        (article_comments("board0", "article0"), Ok(())),
        (article_comments("board1", "article1"), Err(ERR_NO_MATCH)),
    ];
    for (article_comments, expected) in cases {
        t.run_async("", async {
            let result = update_article_comments(&article_comments).await;
            assert_eq!(result, expected);
            if result.is_err() {
                return;
            }
            let query = article_query(&article_comments.bboard_id, &article_comments.article_id);
            let article: Article = ARTICLE_C.get().find_one(&query, None).await.unwrap();
            assert_eq!(
                article.comments_update_nano_ts,
                article_comments.comments_update_nano_ts
            );
        });
    }
}

#[test]
fn test_update_article_comments_by_article_id() {
    let t = go_test!("TestUpdateArticleCommentsByArticleID");
    let _state = setup_test();
    block_on(store_article_with_comments());

    let expected = ArticleSummary {
        bboard_id: "test".into(),
        article_id: "test".into(),
        n_comments: 5,
        update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    };
    t.run_async("", async {
        let (board, article) = ("test".into(), "test".into());
        let update_nano_ts = NanoTS(1334567890000000000);
        let result = update_article_comments_by_article_id(&board, &article, update_nano_ts).await;
        assert_eq!(result, Ok(()));
        let got = get_article_summary(&board, &article).await;
        assert_eq!(got, Ok(Some(expected)));
    });
}

#[test]
fn test_update_article_comments_by_article_id_count_error() {
    let _t = go_test!("TestUpdateArticleCommentsByArticleID_countError");
    let _state = setup_test();
    block_on(async {
        store_article_with_comments().await;
        let (board, article) = ("test".into(), "test".into());
        let update_nano_ts = NanoTS(1334567890000000000);
        update_article_comments_by_article_id(&board, &article, update_nano_ts)
            .await
            .unwrap();

        // a collection with an invalid name makes count_comments fail.
        let client = db::Client::new("mongodb", "127.0.0.1", 27017, mongo_dbname())
            .await
            .unwrap();
        let orig_comment_c = COMMENT_C.get();
        COMMENT_C.set(client.collection(""));
        let update_nano_ts = NanoTS(1434567890000000000);
        let result = update_article_comments_by_article_id(&board, &article, update_nano_ts).await;
        COMMENT_C.set(orig_comment_c);
        assert!(result.is_err());

        let got = get_article_summary(&board, &article).await;
        assert_eq!(got.unwrap().unwrap().n_comments, 5);
    });
}
