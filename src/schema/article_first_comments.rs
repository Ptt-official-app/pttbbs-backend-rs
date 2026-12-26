use super::utils::updated_before;
use super::*;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::NanoTS;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleFirstComments {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";

        pub first_comments_md5: String => FirstCommentsMD5 bson: "first_comments_md5";
        pub first_comments_last_time: NanoTS => FirstCommentsLastTime
            bson: "first_comments_last_time_nano_ts";
        pub first_comments_update_nano_ts: NanoTS => FirstCommentsUpdateNanoTS
            bson: "first_comments_update_nano_ts";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
    }
}

pub async fn update_article_first_comments(first_comments: &ArticleFirstComments) -> Result<()> {
    let query = updated_before(
        &article_not_deleted(&first_comments.bboard_id, &first_comments.article_id),
        ARTICLE_FIRST_COMMENTS_UPDATE_NANO_TS_B,
        first_comments.first_comments_update_nano_ts,
    );
    let article_c = ARTICLE_C.get();
    let r = article_c.update_one_only(&query, first_comments).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
