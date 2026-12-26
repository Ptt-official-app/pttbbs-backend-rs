use mongodb::bson::doc;

use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::types::{ContentID, ManArticleID, NanoTS};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ManArticleDetailSummary {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ManArticleID => ArticleID bson: "aid";
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub level_idx: ManArticleID => LevelIdx bson: "level_idx";
        pub create_time: NanoTS => CreateTime bson: "create_time_nano_ts";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";

        pub title: String => Title bson: "title";
        pub is_dir: bool => IsDir bson: "is_dir";

        /// used by article-summary
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub content_mtime: NanoTS => ContentMTime bson: "content_mtime_nano_ts";
        pub content_md5: String => ContentMD5 bson: "content_md5";
        pub content_id: ContentID => ContentID bson: "content_id";

        pub content_update_nano_ts: NanoTS => ContentUpdateNanoTS bson: "content_update_nano_ts";

        pub idx: isize => Idx bson: "pttidx";
    }
}

pub async fn get_man_article_detail_summary(
    bboard_id: &BBoardID,
    article_id: &ManArticleID,
) -> Result<Option<ManArticleDetailSummary>> {
    let query = man_article_query(bboard_id, article_id);
    let fields = get_fields::<ManArticle, ManArticleDetailSummary>();
    none_if_no_documents(MAN_ARTICLE_C.get().find_one(&query, Some(&fields)).await)
}

pub async fn get_man_article_detail_summaries(
    board_id: &BBoardID,
    level_idx: &ManArticleID,
) -> Result<Slice<ManArticleDetailSummary>> {
    let query = bson_m! {
        MAN_ARTICLE_BBOARD_ID_B => *board_id,
        MAN_ARTICLE_LEVEL_IDX_B => *level_idx,
    };
    let sort_opts = doc! { MAN_ARTICLE_IDX_B: 1 };

    let fields = get_fields::<ManArticle, ManArticleDetailSummary>();
    let man_article_c = MAN_ARTICLE_C.get();
    man_article_c
        .find(&query, 0, Some(&fields), Some(sort_opts))
        .await
}
