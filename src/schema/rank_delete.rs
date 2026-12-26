use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct RankIsDeleted {
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

/// deletes ranks in Database
pub async fn delete_ranks(
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_ARTICLE_ID_B => bson_m! { "$in" => *article_ids },
        ARTICLE_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
    };
    let update = RankIsDeleted {
        is_deleted: true,
        update_nano_ts,
    };
    RANK_C.get().update_many_only(&query, &update).await?;
    Ok(())
}
