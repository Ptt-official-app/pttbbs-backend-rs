use super::utils::{none_if_no_documents, updated_before};
use super::*;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::types::{ManArticleID, NanoTS};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ManArticleContentMTime {
        pub content_mtime: NanoTS => ContentMTime bson: "content_mtime_nano_ts";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
    }
}

pub async fn get_man_article_content_mtime(
    bboard_id: &BBoardID,
    article_id: &ManArticleID,
) -> Result<Option<ManArticleContentMTime>> {
    let query = man_article_query(bboard_id, article_id);
    let fields = get_fields::<ManArticle, ManArticleContentMTime>();
    none_if_no_documents(MAN_ARTICLE_C.get().find_one(&query, Some(&fields)).await)
}

pub async fn update_man_article_content_mtime(
    bboard_id: &BBoardID,
    article_id: &ManArticleID,
    content_mtime: NanoTS,
) -> Result<()> {
    let query = updated_before(
        &man_article_query(bboard_id, article_id),
        MAN_ARTICLE_CONTENT_MTIME_B,
        content_mtime,
    );
    let update = ManArticleContentMTime {
        content_mtime,
        ..Default::default()
    };
    let man_article_c = MAN_ARTICLE_C.get();
    let r = man_article_c.update_one_only(&query, &update).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
