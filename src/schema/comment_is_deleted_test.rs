use super::comment_test::setup_with_comments;
use super::*;
use crate::go_test;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

#[test]
fn test_remove_comment_ids() {
    let t = go_test!("TestRemoveCommentIDs");
    let _state = setup_with_comments();
    for (update_nano_ts, expected) in [(1334567890000000000, 5), (1334567890000000001, 3)] {
        t.run_async("", async {
            let (board, article) = ("test".into(), "test".into());
            let ids = vec![
                "EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ".into(),
                "EYFhmOhgVIA:gmrKWXE7BjV-1U89GcPqHg".into(),
            ];
            let update_nano_ts = NanoTS(update_nano_ts);
            let reason = "some-reason";
            let result =
                remove_comment_ids(&board, &article, &ids.into(), update_nano_ts, reason).await;
            assert_eq!(result, Ok(()));
            let query = comments_not_deleted(&board, &article);
            assert_eq!(COMMENT_C.get().count(&query, 0).await, Ok(expected));
        });
    }
}

#[test]
fn test_delete_comments_by_articles() {
    let t = go_test!("TestDeleteCommentsByArticles");
    let _state = setup_with_comments();
    t.run_async("test deleting comments by articles", async {
        let (board, article) = ("test".into(), "test".into());
        let ids = vec!["test".into()].into();
        let result = delete_comments_by_articles(&board, &ids, now_nano_ts()).await;
        assert_eq!(result, Ok(()));
        assert_eq!(count_comments(&board, &article).await, Ok(0));
    });
}

#[test]
fn a_removed_comment_can_be_recovered() {
    let _state = setup_with_comments();
    block_on(async {
        let (board, article) = (BBoardID::from("test"), ArticleID::from("test"));
        let ids = vec!["test".into()].into();
        delete_comments_by_articles(&board, &ids, now_nano_ts())
            .await
            .unwrap();
        let query = CommentQuery {
            bboard_id: board.clone(),
            article_id: article.clone(),
            comment_id: "EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ".into(),
        };
        recover_comment_ids(&[query]).await.unwrap();
        assert_eq!(count_comments(&board, &article).await, Ok(1));
    });
}
