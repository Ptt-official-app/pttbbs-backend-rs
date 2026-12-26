use super::create_article_test::{lines_of, two_runes};
use super::delete_comments_test::{ArticleWithComment, setup_article_with_comment};
use super::testinit::{TEST_IP, setup_test};
use super::*;
use crate::apitypes::ReplyCommentParams;
use crate::go_test;
use crate::schema::get_all_comment_dbcss;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::NanoTS;

async fn reply(
    user_id: &str,
    article: &ArticleWithComment,
    content: &[&str],
) -> ApiResult<ReplyCommentsResult> {
    let user = UserInfo::new(user_id.into(), true);
    let reply = ReplyCommentParams {
        comment_id: article.comment_id.clone(),
        content: lines_of(content),
    };
    let params = ReplyCommentsParams {
        the_list: vec![Some(reply)].into(),
    };
    let path = ReplyCommentsPath {
        fboard_id: article.path.fboard_id.clone(),
        farticle_id: article.path.farticle_id.clone(),
    };
    reply_comments(TEST_IP, &user, &params, &path, &Context::default()).await
}

#[test]
fn test_reply_comments() {
    let t = go_test!("TestReplyComments");
    let _state = setup_test();
    let article = block_on(async {
        let articles = [
            api_var("testArticleSummary1_b"),
            api_var("testArticleSummary2_b"),
        ];
        let (user_id, board_id) = ("SYSOP".into(), "10_WhoAmI".into());
        let update_nano_ts = NanoTS(123456892000000000);
        let stored = deserialize_user_articles_and_update_db(
            &user_id,
            &board_id,
            &articles,
            update_nano_ts,
            false,
        );
        stored.await.unwrap();
        setup_article_with_comment(two_runes()).await
    });

    t.run_async("", async {
        let got = reply("SYSOP", &article, &["測試2", "測試3"]).await;
        let want = ReplyCommentsResult {
            success: true,

            token_user: "SYSOP".into(),
        };
        assert_eq!(got, Ok(want));
    });
}

/// A user who is not the article owner must be rejected before anything is written to the db.
#[test]
fn test_reply_comments_not_owner() {
    let _t = go_test!("TestReplyComments_notOwner");
    let _state = setup_test();
    block_on(async {
        let article = setup_article_with_comment(lines_of(&["測試0"])).await;
        let got = reply("chhsiao123", &article, &["reply"]).await;
        assert_eq!(got, Err(Failure::new(403, ERR_INVALID_USER)));

        let comments = get_all_comment_dbcss(&article.board_id, &article.article_id).await;
        assert_eq!(comments.unwrap().len(), 1);
    });
}
