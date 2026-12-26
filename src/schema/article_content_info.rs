use super::utils::{none_if_no_documents, updated_before};
use super::*;
use crate::gocompat::error::Result;
use crate::gocompat::{Bytes, GoString, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::{ContentID, NanoTS, Rune, to_board_article_id};
use crate::{bson_m, go_struct};

go_struct! {
    /// ContentInfo
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleContentInfo {
        pub content_md5: String => ContentMD5 bson: "content_md5";

        pub content_id: ContentID => ContentID bson: "content_id";
        pub content: Slice<Slice<Option<Rune>>> => Content bson: "content";
        pub content_prefix: Slice<Slice<Option<Rune>>> => ContentPrefix bson: "content_prefix";
        pub ip: GoString => IP bson: "ip";
        /// ip 的中文呈現, 外國則為國家.
        pub host: GoString => Host bson: "host";
        pub bbs: GoString => BBS bson: "bbs";
        pub content_update_nano_ts: NanoTS => ContentUpdateNanoTS bson: "content_update_nano_ts";

        pub signature_dbcs: Bytes => SignatureDBCS bson: "signature_dbcs";
        pub signature_md5: String => SignatureMD5 bson: "signature_md5";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
    }
}

pub async fn get_article_content_info(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
    is_content: bool,
) -> Result<Option<ArticleContentInfo>> {
    let query = article_query(bboard_id, article_id);
    let fields = get_fields::<Article, ArticleContentInfo>();
    let found = ARTICLE_C.get().find_one(&query, Some(&fields)).await;
    let Some(mut content_info): Option<ArticleContentInfo> = none_if_no_documents(found)? else {
        return Ok(None);
    };

    if content_info.content_id == "" || !is_content {
        return Ok(Some(content_info));
    }

    let content_blocks =
        get_all_content_blocks(bboard_id, article_id, &content_info.content_id).await?;
    content_info.content = content_blocks_to_content(content_blocks);
    Ok(Some(content_info))
}

pub(super) fn content_blocks_to_content(
    content_blocks: Slice<ContentBlock>,
) -> Slice<Slice<Option<Rune>>> {
    let contents = content_blocks.into_iter().map(|each| each.content);
    contents.flatten().collect()
}

pub async fn update_article_content_info(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content_info: &ArticleContentInfo,
) -> Result<()> {
    let article_c = ARTICLE_C.get();
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_ARTICLE_ID_B => *article_id,
        ARTICLE_BOARD_ARTICLE_ID_B => to_board_article_id(board_id, article_id),
    };
    let r = article_c.create_only(&query, content_info).await?;
    if r.upserted_count > 0 {
        return Ok(());
    }

    let query = updated_before(
        &article_not_deleted(board_id, article_id),
        ARTICLE_CONTENT_UPDATE_NANO_TS_B,
        content_info.content_update_nano_ts,
    );
    let r = article_c.update_one_only(&query, content_info).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
