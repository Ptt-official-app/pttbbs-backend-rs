use super::utils::{none_if_no_documents, updated_before};
use super::*;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::NanoTS;

go_struct! {
    /// ContentMTime
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleContentMTime {
        pub content_mtime: NanoTS => ContentMTime bson: "content_mtime_nano_ts";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
    }
}

pub async fn get_article_content_mtime(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
) -> Result<Option<ArticleContentMTime>> {
    let query = article_query(bboard_id, article_id);
    let fields = get_fields::<Article, ArticleContentMTime>();
    none_if_no_documents(ARTICLE_C.get().find_one(&query, Some(&fields)).await)
}

pub async fn update_article_content_mtime(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
    content_mtime: NanoTS,
) -> Result<()> {
    let query = updated_before(
        &article_not_deleted(bboard_id, article_id),
        ARTICLE_CONTENT_MTIME_B,
        content_mtime,
    );
    let update = ArticleContentMTime {
        content_mtime,
        ..Default::default()
    };
    let r = ARTICLE_C.get().update_one_only(&query, &update).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
