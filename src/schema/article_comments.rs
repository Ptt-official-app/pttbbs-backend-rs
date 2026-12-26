use super::utils::updated_before;
use super::*;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::NanoTS;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleComments {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";

        pub n_comments: isize => NComments bson: "n_comments";

        pub comments_update_nano_ts: NanoTS => CommentsUpdateNanoTS
            bson: "comments_update_nano_ts";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
    }
}

pub async fn update_article_comments_by_article_id(
    board_id: &BBoardID,
    article_id: &ArticleID,
    update_nano_ts: NanoTS,
) -> Result<()> {
    // do not persist a bogus n_comments with a newer timestamp.
    let n_comments = count_comments(board_id, article_id).await?;

    update_article_comments(&ArticleComments {
        bboard_id: board_id.clone(),
        article_id: article_id.clone(),
        n_comments,
        comments_update_nano_ts: update_nano_ts,
        ..Default::default()
    })
    .await
}

/// We've already have article-content-info, we don't do create UpdateArticleComments
pub async fn update_article_comments(article_comments: &ArticleComments) -> Result<()> {
    let query = updated_before(
        &article_not_deleted(&article_comments.bboard_id, &article_comments.article_id),
        ARTICLE_COMMENTS_UPDATE_NANO_TS_B,
        article_comments.comments_update_nano_ts,
    );
    let article_c = ARTICLE_C.get();
    let r = article_c.update_one_only(&query, article_comments).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
