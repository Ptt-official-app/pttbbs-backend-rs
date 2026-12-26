use super::testinit::set_is_test;
use super::{CommentQueue, ERR_QUEUE_SHUTDOWN, close, queue_comment_dbcs};
use crate::dbcs::parse_first_comments;
use crate::go_test;
use crate::gocompat::Slice;
use crate::schema::{
    COMMENT_ARTICLE_ID_B, COMMENT_BBOARD_ID_B, COMMENT_C, Comment, update_comments,
};
use crate::testutil::fixture::dbcs_var;
use crate::testutil::{block_on, serial};
use crate::types::NanoTS;
use crate::{bson_m, db, schema, types};

fn comment_queue() -> CommentQueue {
    CommentQueue {
        bboard_id: "test".into(),
        article_id: "test11".into(),
        owner_id: "testOwner".into(),
        comment_dbcs: dbcs_var("test11", "testComment11"),
        article_create_time: NanoTS(1608551120000000000),
        article_mtime: NanoTS(1608567097000000000),
        update_nano_ts: NanoTS(1688888888000000001),
    }
}

#[test]
fn test_queue_comment_dbcs() {
    let t = go_test!("TestQueueCommentDBCS");
    let _types = types::testinit::set_is_test();
    let _db = db::testinit::set_is_test();
    let _schema = schema::testinit::set_is_test();
    let _queue = set_is_test();

    t.run_async("", async {
        let q = comment_queue();
        let first = parse_first_comments(
            &q.bboard_id,
            &q.article_id,
            &q.owner_id,
            q.article_create_time,
            q.article_mtime,
            &q.comment_dbcs,
            "",
        );
        let first_comments = first.await.unwrap().first_comments;
        update_comments(&first_comments, NanoTS(1688888888000000000))
            .await
            .unwrap();

        queue_comment_dbcs(q.clone()).unwrap();
        close().await;

        let query = bson_m! {
            COMMENT_BBOARD_ID_B => q.bboard_id,
            COMMENT_ARTICLE_ID_B => q.article_id,
        };
        let mut got: Slice<Comment> = COMMENT_C.get().find(&query, 0, None, None).await.unwrap();
        got.sort_by_key(|comment| comment.sort_time);
        for comment in got.iter_mut() {
            comment.update_nano_ts = NanoTS(0);
        }

        let mut expected: Slice<Comment> = dbcs_var("test11", "testFullFirstComments11");
        let the_rest: Slice<Comment> = dbcs_var("test11", "testFullTheRestComments11");
        expected.extend(the_rest);
        assert_eq!(got, expected);
    });
}

#[test]
fn comments_are_refused_when_the_queue_is_closed() {
    let _serial = serial();
    block_on(close());
    assert_eq!(queue_comment_dbcs(comment_queue()), Err(ERR_QUEUE_SHUTDOWN));
}
