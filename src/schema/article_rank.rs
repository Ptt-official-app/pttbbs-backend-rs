use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleRank {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";

        /// 評價
        pub rank: isize => Rank bson: "rank";
        pub rank_to_update_nano_ts: NanoTS => RankToUpdateNanoTS bson: "rank_to_update_nano_ts";
        pub rank_update_nano_ts: NanoTS => RankUpdateNanoTS bson: "rank_update_nano_ts";
    }
}

/// Returns the new rank.
pub async fn update_article_rank(
    board_id: &BBoardID,
    article_id: &ArticleID,
    diff_rank: isize,
    update_nano_ts: NanoTS,
) -> Result<isize> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_ARTICLE_ID_B => *article_id,
    };
    let update = bson_m! {
        "$inc" => bson_m! { ARTICLE_RANK_B => diff_rank },
        "$set" => bson_m! { ARTICLE_RANK_TO_UPDATE_NANO_TS_B => update_nano_ts },
    };

    let article_c = ARTICLE_C.get();
    let r = article_c
        .find_one_and_update_no_set(&query, &update, true)
        .await?;
    let article_rank: ArticleRank = r.decode()?;
    Ok(article_rank.rank)
}
