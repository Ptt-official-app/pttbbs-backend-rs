use mongodb::bson::{Bson, Document};

use super::utils::updated_before;
use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

pub static RANK_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Rank {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub owner: UUserID => Owner bson: "owner";

        pub rank: isize => Rank bson: "rank";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct RankAgged {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";

        pub rank: isize => Rank bson: "rank";
    }
}

pub const RANK_BBOARD_ID_B: &str = "bid";
pub const RANK_ARTICLE_ID_B: &str = "aid";
pub const RANK_OWNER_B: &str = "owner";
pub const RANK_RANK_B: &str = "rank";
pub const RANK_UPDATE_NANO_TS_B: &str = "update_nano_ts";

/// The rank of each of the articles, or of all articles of the board if `article_ids` is nil.
pub async fn sum_rank_by_board_id(
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
) -> Result<Slice<RankAgged>> {
    let mut query = bson_m! { RANK_BBOARD_ID_B => *board_id };
    if !article_ids.is_nil() {
        query.set(RANK_ARTICLE_ID_B, &bson_m! { "$in" => *article_ids });
    }
    let group = bson_m! {
        "_id" => bson_m! { RANK_ARTICLE_ID_B => format!("${RANK_ARTICLE_ID_B}") },
        "sum" => sum_of_ranks(),
    };

    let mut ret = Slice::nil();
    for each in RANK_C.get().aggregate(&query, &group).await? {
        let id = each.get_document("_id");
        let Ok(article_id) = id.and_then(|id| id.get_str(RANK_ARTICLE_ID_B)) else {
            panic!("interface conversion: the group has no article: {each}");
        };
        ret.push(RankAgged {
            bboard_id: board_id.clone(),
            article_id: article_id.into(),
            rank: sum(&each),
        });
    }
    Ok(ret)
}

fn sum_of_ranks() -> crate::db::M {
    bson_m! { "$sum" => format!("${RANK_RANK_B}") }
}

/// Panics on a sum beyond the range of `int32`, as Go does.
fn sum(group: &Document) -> isize {
    match group.get_i32("sum") {
        Ok(sum) => sum as isize,
        Err(e) => panic!("interface conversion: {e}"),
    }
}

pub async fn sum_rank(board_id: &BBoardID, article_id: &ArticleID) -> Result<isize> {
    let query = bson_m! {
        RANK_BBOARD_ID_B => *board_id,
        RANK_ARTICLE_ID_B => *article_id,
    };
    let group = bson_m! { "_id" => Bson::Null, "sum" => sum_of_ranks() };

    let rets = RANK_C.get().aggregate(&query, &group).await?;
    Ok(rets.first().map_or(0, sum))
}

/// Returns the previous rank of the owner, or 0 if there was none.
pub async fn update_rank(
    board_id: &BBoardID,
    article_id: &ArticleID,
    owner_id: &UUserID,
    rank: isize,
    update_nano_ts: NanoTS,
) -> Result<isize> {
    let query = bson_m! {
        RANK_BBOARD_ID_B => *board_id,
        RANK_ARTICLE_ID_B => *article_id,
        RANK_OWNER_B => *owner_id,
    };
    let the_rank = Rank {
        bboard_id: board_id.clone(),
        article_id: article_id.clone(),
        owner: owner_id.clone(),
        rank,
        update_nano_ts,
    };

    let rank_c = RANK_C.get();
    let r = rank_c.create_only(&query, &the_rank).await?;
    if r.upserted_count > 0 {
        return Ok(0);
    }

    let query = updated_before(&query, RANK_UPDATE_NANO_TS_B, update_nano_ts);
    let r = rank_c.find_one_and_update(&query, &the_rank, false).await?;
    let orig_rank: Rank = r.decode()?;
    Ok(orig_rank.rank)
}
