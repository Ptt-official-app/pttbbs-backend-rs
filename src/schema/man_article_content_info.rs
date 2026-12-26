use super::utils::{none_if_no_documents, not_exists, updated_before};
use super::*;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::types::{ContentID, ManArticleID, NanoTS, Rune};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ManArticleContentInfo {
        pub content_md5: String => ContentMD5 bson: "content_md5";
        pub content_id: ContentID => ContentID bson: "content_id";
        pub content: Slice<Slice<Option<Rune>>> => Content bson: "content";
        pub content_update_nano_ts: NanoTS => ContentUpdateNanoTS bson: "content_update_nano_ts";
    }
}

pub async fn get_man_article_content_info(
    bboard_id: &BBoardID,
    article_id: &ManArticleID,
    is_content: bool,
) -> Result<Option<ManArticleContentInfo>> {
    let query = man_article_query(bboard_id, article_id);
    let fields = get_fields::<ManArticle, ManArticleContentInfo>();
    let found = MAN_ARTICLE_C.get().find_one(&query, Some(&fields)).await;
    let Some(mut content_info): Option<ManArticleContentInfo> = none_if_no_documents(found)? else {
        return Ok(None);
    };

    if content_info.content_id == "" || !is_content {
        return Ok(Some(content_info));
    }

    let content_blocks =
        get_all_man_content_blocks(bboard_id, article_id, &content_info.content_id).await?;
    content_info.content = content_blocks_to_content(content_blocks);
    Ok(Some(content_info))
}

pub async fn update_man_article_content_info(
    bboard_id: &BBoardID,
    article_id: &ManArticleID,
    content_info: &ManArticleContentInfo,
) -> Result<()> {
    let man_article_c = MAN_ARTICLE_C.get();
    let query = man_article_query(bboard_id, article_id);
    let r = man_article_c.create_only(&query, content_info).await?;
    if r.upserted_count > 0 {
        return Ok(());
    }

    let query = updated_before(
        &query.with(MAN_ARTICLE_IS_DELETED_B, &not_exists()),
        MAN_ARTICLE_CONTENT_UPDATE_NANO_TS_B,
        content_info.content_update_nano_ts,
    );
    let r = man_article_c.update_one_only(&query, content_info).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
