use mongodb::bson::doc;

use super::utils::{none_if_no_documents, not_exists};
use super::*;
use crate::gocompat::error::Result;
use crate::gocompat::{GoString, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::pttbbs::ptttype::{FileMode, SubjectType};
use crate::types::{BoardArticleID, ContentID, NanoTS};
use crate::{bson_m, go_struct};

go_struct! {
    /// ArticleDetailSummary
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleDetailSummary {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub board_article_id: BoardArticleID => BoardArticleID bson: "baid";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub create_time: NanoTS => CreateTime bson: "create_time_nano_ts";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";

        pub recommend: isize => Recommend bson: "recommend";
        pub owner: UUserID => Owner bson: "owner";
        pub title: String => Title bson: "title";
        pub money: isize => Money bson: "money";
        pub class: String => Class bson: "class";
        pub filemode: FileMode => Filemode bson: "mode";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub content_mtime: NanoTS => ContentMTime bson: "content_mtime_nano_ts";
        pub content_md5: String => ContentMD5 bson: "content_md5";
        pub content_id: ContentID => ContentID bson: "content_id";
        pub content_update_nano_ts: NanoTS => ContentUpdateNanoTS bson: "content_update_nano_ts";

        pub first_comments_md5: String => FirstCommentsMD5 bson: "first_comments_md5";
        pub first_comments_last_time: NanoTS => FirstCommentsLastTime
            bson: "first_comments_last_time_nano_ts";
        pub first_comments_update_nano_ts: NanoTS => FirstCommentsUpdateNanoTS
            bson: "first_comments_update_nano_ts";

        pub n_comments: isize => NComments bson: "n_comments";
        pub comments_update_nano_ts: NanoTS => CommentsUpdateNanoTS
            bson: "comments_update_nano_ts";

        pub ip: GoString => IP bson: "ip";
        /// ip 的中文呈現, 外國則為國家.
        pub host: GoString => Host bson: "host";
        pub bbs: GoString => BBS bson: "bbs";

        /// 評價
        pub rank: isize => Rank bson: "rank";
        pub rank_update_nano_ts: NanoTS => RankUpdateNanoTS bson: "rank_update_nano_ts";

        pub idx: String => Idx bson: "pttidx";

        pub subject_type: SubjectType => SubjectType bson: "subject_type";
    }
}

pub async fn get_article_detail_summary(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
) -> Result<Option<ArticleDetailSummary>> {
    let query = article_query(bboard_id, article_id);
    let fields = get_fields::<Article, ArticleDetailSummary>();
    none_if_no_documents(ARTICLE_C.get().find_one(&query, Some(&fields)).await)
}

pub async fn get_article_detail_summaries(
    board_id: &BBoardID,
    start_idx: &str,
    descending: bool,
    limit: isize,
    with_deleted: bool,
) -> Result<Slice<ArticleDetailSummary>> {
    let mut query = bson_m! { ARTICLE_BBOARD_ID_B => *board_id };
    if !start_idx.is_empty() {
        let the_dir = if descending { "$lte" } else { "$gte" };
        query.set(ARTICLE_IDX_B, &bson_m! { the_dir => start_idx.to_string() });
    }
    if !with_deleted {
        query.set(ARTICLE_IS_DELETED_B, &not_exists());
    }

    let order = if descending { -1 } else { 1 };
    let sort_opts = doc! { ARTICLE_IDX_B: order, ARTICLE_ARTICLE_ID_B: order };

    let fields = get_fields::<Article, ArticleDetailSummary>();
    let article_c = ARTICLE_C.get();
    article_c
        .find(&query, limit as i64, Some(&fields), Some(sort_opts))
        .await
}
