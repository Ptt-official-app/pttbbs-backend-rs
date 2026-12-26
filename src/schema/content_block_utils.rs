//! What the content blocks of articles and of man pages have in common.

use mongodb::bson::doc;

use super::utils::{create_missing, set_and_unset, updated_before};
use super::*;
use crate::bson_m;
use crate::db::{Collection, UpdatePair};
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::{ContentID, NanoTS};

pub(super) async fn get_content_block(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content_id: &ContentID,
    idx: isize,
    coll: &Collection,
) -> Result<ContentBlock> {
    let query = bson_m! {
        CONTENT_BLOCK_BBOARD_ID_B => *board_id,
        CONTENT_BLOCK_ARTICLE_ID_B => *article_id,
        CONTENT_BLOCK_CONTENT_ID_B => *content_id,
        CONTENT_BLOCK_IDX_B => idx,
    };
    coll.find_one(&query, None).await
}

pub(super) async fn get_content_blocks(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content_id: &ContentID,
    start_idx: isize,
    n: i64,
    coll: &Collection,
) -> Result<Slice<ContentBlock>> {
    let query = bson_m! {
        CONTENT_BLOCK_BBOARD_ID_B => *board_id,
        CONTENT_BLOCK_ARTICLE_ID_B => *article_id,
        CONTENT_BLOCK_CONTENT_ID_B => *content_id,
        CONTENT_BLOCK_IDX_B => bson_m! { "$gte" => start_idx },
    };
    let sort = doc! { CONTENT_BLOCK_IDX_B: 1 };
    coll.find(&query, n, None, Some(sort)).await
}

pub(super) async fn update_content_blocks(
    content_blocks: &[ContentBlock],
    update_nano_ts: NanoTS,
    coll: &Collection,
) -> Result<()> {
    for block in content_blocks.chunks(MAX_CONTENT_BLOCK as usize) {
        update_content_blocks_core(block, update_nano_ts, coll).await?;
    }
    Ok(())
}

async fn update_content_blocks_core(
    content_blocks: &[ContentBlock],
    update_nano_ts: NanoTS,
    coll: &Collection,
) -> Result<()> {
    let existing = create_missing(coll, content_blocks, |each| ContentBlockQuery {
        bboard_id: each.bboard_id.clone(),
        article_id: each.article_id.clone(),
        content_id: each.content_id.clone(),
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
                CONTENT_BLOCK_BBOARD_ID_B => each.bboard_id,
                CONTENT_BLOCK_ARTICLE_ID_B => each.article_id,
                CONTENT_BLOCK_CONTENT_ID_B => each.content_id,
                CONTENT_BLOCK_IDX_B => each.idx,
            };
            let filter = updated_before(&filter, CONTENT_BLOCK_UPDATE_NANO_TS_B, update_nano_ts);
            UpdatePair::new(&filter, &set_and_unset(each, &[CONTENT_BLOCK_IS_DELETED_B]))
        })
        .collect();
    coll.bulk_update_one_only_no_set(&updates).await?;
    Ok(())
}
