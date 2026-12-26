use super::create_article_test::{create_test_article, lines_of, store_sysop_and_board, two_runes};
use super::testinit::{TEST_IP, deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::apitypes::DeleteCommentParams;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::pttbbs::ptttype::COMMENT_TYPE_RECOMMEND;
use crate::schema::get_comment_map_by_comment_ids;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{CommentID, NanoTS, Rune};

/// An article of SYSOP on the board SYSOP with a comment of SYSOP. The user chhsiao123 exists, too.
pub(super) struct ArticleWithComment {
    pub(super) board_id: BBoardID,
    pub(super) article_id: ArticleID,
    pub(super) path: DeleteCommentsPath,
    pub(super) comment_id: CommentID,
}

pub(super) async fn setup_article_with_comment(
    content: Slice<Slice<Option<Rune>>>,
) -> ArticleWithComment {
    store_sysop_and_board("testBoardSummarySYSOP_b").await;
    let other = api_var("testUserChhsiao123_b");
    deserialize_user_detail_and_update_db_for_test(&other, NanoTS(123456891000000000)).await;
    let article = create_test_article("SYSOP", content).await;

    let user = UserInfo::new("SYSOP".into(), true);
    let params = CreateCommentParams {
        comment_type: COMMENT_TYPE_RECOMMEND,
        content: "test123".into(),
    };
    let path = CreateCommentPath {
        fboard_id: article.fboard_id.clone(),
        farticle_id: article.article_id.clone(),
    };
    let comment = create_comment(TEST_IP, &user, &params, &path, &Context::default()).await;

    ArticleWithComment {
        board_id: to_board_id(&article.fboard_id).await.unwrap(),
        article_id: article.article_id.to_article_id(),
        path: DeleteCommentsPath {
            fboard_id: article.fboard_id,
            farticle_id: article.article_id,
        },
        comment_id: comment.unwrap().comment_id,
    }
}

async fn delete(
    user_id: &str,
    path: &DeleteCommentsPath,
    comment_id: CommentID,
    reason: &str,
) -> ApiResult<DeleteCommentsResult> {
    let user = UserInfo::new(user_id.into(), true);
    let delete = DeleteCommentParams {
        comment_id,
        reason: reason.into(),
    };
    let params = DeleteCommentsParams {
        the_list: vec![Some(delete)].into(),
    };
    delete_comments(TEST_IP, &user, &params, path, &Context::default()).await
}

#[test]
fn test_delete_comments() {
    let t = go_test!("TestDeleteComments");
    let _state = setup_test();
    let article = block_on(setup_article_with_comment(two_runes()));

    t.run_async("", async {
        let got = delete("SYSOP", &article.path, article.comment_id, "誤植").await;
        let want = DeleteCommentsResult {
            success: true,
            token_user: "SYSOP".into(),
        };
        assert_eq!(got, Ok(want));
    });
}

/// A user who is not the article owner must be rejected, and the cached comment must stay
/// untouched.
#[test]
fn test_delete_comments_not_owner() {
    let _t = go_test!("TestDeleteComments_notOwner");
    let _state = setup_test();
    block_on(async {
        let article = setup_article_with_comment(lines_of(&["測試0"])).await;
        let comment_id = article.comment_id;
        let got = delete("chhsiao123", &article.path, comment_id.clone(), "x").await;
        assert_eq!(got, Err(Failure::new(403, ERR_INVALID_USER)));

        let comment_ids = vec![comment_id.clone()].into();
        let comment_map =
            get_comment_map_by_comment_ids(&article.board_id, &article.article_id, &comment_ids);
        let comment_map = comment_map.await.unwrap();
        let comment = comment_map.get(&comment_id).unwrap();
        assert_eq!(comment.the_type, COMMENT_TYPE_RECOMMEND);
    });
}

#[test]
fn test_delete_comments_unknown_comment_id() {
    let _t = go_test!("TestDeleteComments_unknownCommentID");
    let _state = setup_test();
    block_on(async {
        let article = setup_article_with_comment(lines_of(&["測試0"])).await;
        let got = delete("SYSOP", &article.path, "no-such-cid".into(), "x").await;
        assert_eq!(got, Err(Failure::new(400, ERR_INVALID_PARAMS)));
    });
}
