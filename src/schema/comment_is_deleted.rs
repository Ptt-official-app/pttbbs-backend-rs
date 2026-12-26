use super::*;
use crate::db::UpdatePair;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::{CommentID, NanoTS};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CommentIsDeleted {
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

/// Assuming that the data already exists,
/// no need to check that update-nano-ts does not exists.
///
/// The reason is not stored.
pub async fn remove_comment_ids(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
    to_remove_comment_ids: &Slice<CommentID>,
    update_nano_ts: NanoTS,
    _reason: &str,
) -> Result<()> {
    if to_remove_comment_ids.is_empty() {
        return Ok(());
    }

    let query = comments_with_ids(bboard_id, article_id, to_remove_comment_ids).with(
        COMMENT_UPDATE_NANO_TS_B,
        &bson_m! { "$lt" => update_nano_ts },
    );
    let update = CommentIsDeleted {
        is_deleted: true,
        update_nano_ts,
    };
    COMMENT_C.get().update_many_only(&query, &update).await?;
    Ok(())
}

/// We need to use $unset to remove IS_DELETED
/// IS_DELETED should never be false. (we use omitempty to avoid this issue.)
pub async fn recover_comment_ids(comment_queries: &[CommentQuery]) -> Result<()> {
    let update = bson_m! {
        "$unset" => bson_m! {
            COMMENT_IS_DELETED_B => true,
            COMMENT_DELETE_REASON_B => true,
        },
    };
    let pairs = comment_queries.iter();
    let pairs: Vec<UpdatePair> = pairs.map(|each| UpdatePair::new(each, &update)).collect();
    let comment_c = COMMENT_C.get();
    comment_c.bulk_update_one_only_no_set(&pairs).await?;
    Ok(())
}

/// deletes all comments in deleted articles
pub async fn delete_comments_by_articles(
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_ARTICLE_ID_B => bson_m! { "$in" => *article_ids },
        ARTICLE_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
    };
    let update = CommentIsDeleted {
        is_deleted: true,
        update_nano_ts,
    };
    COMMENT_C.get().update_many_only(&query, &update).await?;
    Ok(())
}
