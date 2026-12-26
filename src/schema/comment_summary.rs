use mongodb::bson::doc;

use super::utils::{not_exists, set_and_unset};
use super::*;
use crate::db::UpdatePair;
use crate::gocompat::error::Result;
use crate::gocompat::{GoString, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::pttbbs::ptttype::{COMMENT_TYPE_BASIC, CommentType};
use crate::types::{CommentID, NanoTS, Rune};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CommentSummary {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";

        pub comment_id: CommentID => CommentID bson: "cid";
        pub the_type: CommentType => TheType bson: "type";
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";

        pub create_time: NanoTS => CreateTime bson: "create_time_nano_ts";
        pub owner: GoString => Owner bson: "owner";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub content: Slice<Slice<Option<Rune>>> => Content bson: "content";
        pub sort_time: NanoTS => SortTime bson: "sort_time_nano_ts";
    }
}

/// get comment summaries with startNanoTS <= createTime  < endNanoTS (excluding endNanoTS)
pub async fn get_comment_summaries(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
    start_nano_ts: NanoTS,
    end_nano_ts: NanoTS,
) -> Result<Slice<CommentSummary>> {
    let query = bson_m! {
        COMMENT_BBOARD_ID_B => *bboard_id,
        COMMENT_ARTICLE_ID_B => *article_id,
        COMMENT_CREATE_TIME_B => bson_m! { "$gte" => start_nano_ts, "$lt" => end_nano_ts },
    };
    let fields = get_fields::<Comment, CommentSummary>();
    COMMENT_C.get().find(&query, 0, Some(&fields), None).await
}

pub async fn get_basic_comment_summaries_by_owner_id(
    owner_id: &UUserID,
    start_sort_time: NanoTS,
    descending: bool,
    limit: isize,
) -> Result<Slice<CommentSummary>> {
    let mut query = bson_m! {
        COMMENT_OWNER_B => *owner_id,
        COMMENT_THE_TYPE_B => bson_m! { "$lte" => COMMENT_TYPE_BASIC },
        COMMENT_IS_DELETED_B => not_exists(),
    };
    if start_sort_time != NanoTS(0) {
        let the_dir = if descending { "$lte" } else { "$gte" };
        query.set(COMMENT_SORT_TIME_B, &bson_m! { the_dir => start_sort_time });
    }
    let sort_opts = doc! { COMMENT_SORT_TIME_B: if descending { -1 } else { 1 } };

    let comment_c = COMMENT_C.get();
    comment_c
        .find(&query, limit as i64, None, Some(sort_opts))
        .await
}

pub async fn update_comment_summaries(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
    comment_summaries: &[CommentSummary],
    update_nano_ts: NanoTS,
) -> Result<()> {
    for block in comment_summaries.chunks(MAX_COMMENT_SUMMARY_BLOCK.get() as usize) {
        update_comment_summaries_core(bboard_id, article_id, block, update_nano_ts).await?;
    }
    Ok(())
}

/// this is to update only, must be with updateNanoTS.
async fn update_comment_summaries_core(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
    comment_summaries: &[CommentSummary],
    update_nano_ts: NanoTS,
) -> Result<()> {
    let updates: Vec<UpdatePair> = comment_summaries
        .iter()
        .map(|each| {
            let query = bson_m! {
                COMMENT_BBOARD_ID_B => *bboard_id,
                COMMENT_ARTICLE_ID_B => *article_id,
                COMMENT_COMMENT_ID_B => each.comment_id,
                COMMENT_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
            };
            let removed = [COMMENT_IS_DELETED_B, COMMENT_DELETE_REASON_B];
            UpdatePair::new(&query, &set_and_unset(each, &removed))
        })
        .collect();
    let comment_c = COMMENT_C.get();
    comment_c.bulk_update_one_only_no_set(&updates).await?;
    Ok(())
}
