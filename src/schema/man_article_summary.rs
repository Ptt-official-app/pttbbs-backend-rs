use mongodb::bson::doc;

use super::utils::{create_missing, not_exists, updated_before};
use super::*;
use crate::db::UpdatePair;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::mand::Entry;
use crate::pttbbs::bbs::BBoardID;
use crate::types::{ManArticleID, NanoTS};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ManArticleSummary {
        pub bboard_id: BBoardID => BBoardID bson: "bid";

        pub article_id: ManArticleID => ArticleID bson: "aid";
        pub level_idx: ManArticleID => LevelIdx bson: "level_idx";

        pub create_time: NanoTS => CreateTime bson: "create_time_nano_ts";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";

        pub title: String => Title bson: "title";
        pub is_dir: bool => IsDir bson: "is_dir";

        /// used by article-summary
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub idx: isize => Idx bson: "pttidx";
    }
}

/// Panics on an entry without a path, as Go does.
pub fn new_man_article_summary_from_pb(
    entry: &Entry,
    board_id: &BBoardID,
    level_idx: &ManArticleID,
    update_nano_ts: NanoTS,
    idx: isize,
) -> ManArticleSummary {
    let article_id = ManArticleID(entry.path.clone());
    let create_time = article_id.to_create_time();

    ManArticleSummary {
        bboard_id: board_id.clone(),
        level_idx: level_idx.clone(),
        article_id,

        create_time,
        mtime: create_time,

        title: entry.title.clone(),
        is_dir: entry.is_dir,

        update_nano_ts,

        idx,
    }
}

pub async fn update_man_article_summaries(
    article_summaries: &[ManArticleSummary],
    update_nano_ts: NanoTS,
) -> Result<()> {
    if article_summaries.is_empty() {
        return Ok(());
    }

    let man_article_c = MAN_ARTICLE_C.get();
    let existing = create_missing(&man_article_c, article_summaries, |each| ManArticleQuery {
        bboard_id: each.bboard_id.clone(),
        level_idx: each.level_idx.clone(),
        idx: each.idx,
    })
    .await?;
    if existing.is_empty() {
        return Ok(());
    }

    let updates: Vec<UpdatePair> = existing
        .into_iter()
        .map(|each| {
            let filter = bson_m! {
                MAN_ARTICLE_BBOARD_ID_B => each.bboard_id,
                MAN_ARTICLE_LEVEL_IDX_B => each.level_idx,
                MAN_ARTICLE_IDX_B => each.idx,
                MAN_ARTICLE_IS_DELETED_B => not_exists(),
            };
            let filter = updated_before(&filter, MAN_ARTICLE_UPDATE_NANO_TS_B, update_nano_ts);
            UpdatePair::new(&filter, each)
        })
        .collect();
    man_article_c.bulk_update_one_only(&updates).await?;
    Ok(())
}

/// Removes the entries of the level from `idx` on.
pub async fn remove_man_article_summaries(
    board_id: &BBoardID,
    level_idx: &ManArticleID,
    idx: isize,
) -> Result<()> {
    let query = bson_m! {
        MAN_ARTICLE_BBOARD_ID_B => *board_id,
        MAN_ARTICLE_LEVEL_IDX_B => *level_idx,
        MAN_ARTICLE_IDX_B => bson_m! { "$gte" => idx },
    };
    MAN_ARTICLE_C.get().remove(&query).await
}

pub async fn get_man_article_summaries(
    board_id: &BBoardID,
    level_idx: &ManArticleID,
) -> Result<Slice<ManArticleSummary>> {
    let query = bson_m! {
        MAN_ARTICLE_BBOARD_ID_B => *board_id,
        MAN_ARTICLE_LEVEL_IDX_B => *level_idx,
    };
    let sort_opts = doc! { MAN_ARTICLE_IDX_B: 1 };

    let fields = get_fields::<ManArticle, ManArticleSummary>();
    let man_article_c = MAN_ARTICLE_C.get();
    man_article_c
        .find(&query, 0, Some(&fields), Some(sort_opts))
        .await
}
