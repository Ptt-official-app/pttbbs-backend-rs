use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleIsDeleted {
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

/// deletes articles in Database
pub async fn delete_articles(
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_ARTICLE_ID_B => bson_m! { "$in" => *article_ids },
        ARTICLE_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
    };
    let update = ArticleIsDeleted {
        is_deleted: true,
        update_nano_ts,
    };
    ARTICLE_C.get().update_many_only(&query, &update).await?;
    Ok(())
}

/// deletes articles in Database
pub async fn delete_articles_by_board_id(
    board_id: &BBoardID,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
    };
    let update = ArticleIsDeleted {
        is_deleted: true,
        update_nano_ts,
    };
    ARTICLE_C.get().update_many_only(&query, &update).await?;
    Ok(())
}
