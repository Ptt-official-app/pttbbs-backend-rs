use super::article_content_info_test::store_content_info;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

async fn is_deleted() -> bool {
    let summary = get_article_summary(&"board0".into(), &"article0".into()).await;
    summary.unwrap().unwrap().is_deleted
}

#[test]
fn test_delete_articles() {
    let t = go_test!("TestDeleteArticles");
    let _state = setup_test();
    block_on(store_content_info());

    t.run_async("test deleting articles", async {
        let ids = vec!["article1".into()].into();
        let result = delete_articles(&"board0".into(), &ids, now_nano_ts()).await;
        assert_eq!(result, Ok(()));
        assert!(!is_deleted().await, "another article is deleted");
    });
}

#[test]
fn test_delete_articles_by_board_id() {
    let t = go_test!("TestDeleteArticlesByBoardID");
    let _state = setup_test();
    block_on(store_content_info());

    t.run_async("test deleting articles", async {
        let result = delete_articles_by_board_id(&"board0".into(), now_nano_ts()).await;
        assert_eq!(result, Ok(()));
        // Without update_nano_ts, an article is not older than the call.
        assert!(!is_deleted().await);
    });
}

#[test]
fn only_older_articles_of_the_board_are_deleted() {
    let _state = setup_test();
    block_on(async {
        let summary = |board_id: &str, article_id: &str, update_nano_ts| ArticleSummary {
            bboard_id: board_id.into(),
            article_id: article_id.into(),
            update_nano_ts,
            ..Default::default()
        };
        let now = now_nano_ts();
        let one = NanoTS(1);
        let summaries = [
            summary("board0", "older", now - one),
            summary("board0", "same time", now),
            summary("board1", "older", now - one),
        ];
        update_article_summaries(&summaries, now).await.unwrap();
        let result = delete_articles_by_board_id(&"board0".into(), now).await;
        assert_eq!(result, Ok(()));
        for (each, expected) in summaries.iter().zip([true, false, false]) {
            let got = get_article_summary(&each.bboard_id, &each.article_id).await;
            assert_eq!(got.unwrap().unwrap().is_deleted, expected, "{each:?}");
        }
    });
}
