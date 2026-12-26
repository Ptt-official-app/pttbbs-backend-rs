use super::content_block_utils as utils;
use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::{ContentID, ManArticleID, NanoTS};

pub static MAN_CONTENT_BLOCK_C: CollectionSlot = CollectionSlot::new();

fn article_id(man_article_id: &ManArticleID) -> ArticleID {
    ArticleID(man_article_id.0.clone())
}

/// Err: `db::ERR_NO_DOCUMENTS`
pub async fn get_man_content_block(
    board_id: &BBoardID,
    man_article_id: &ManArticleID,
    content_id: &ContentID,
    idx: isize,
) -> Result<ContentBlock> {
    let (article_id, coll) = (article_id(man_article_id), MAN_CONTENT_BLOCK_C.get());
    utils::get_content_block(board_id, &article_id, content_id, idx, &coll).await
}

pub async fn get_man_content_blocks(
    board_id: &BBoardID,
    man_article_id: &ManArticleID,
    content_id: &ContentID,
    start_idx: isize,
    n: i64,
) -> Result<Slice<ContentBlock>> {
    let (article_id, coll) = (article_id(man_article_id), MAN_CONTENT_BLOCK_C.get());
    utils::get_content_blocks(board_id, &article_id, content_id, start_idx, n, &coll).await
}

pub async fn get_all_man_content_blocks(
    board_id: &BBoardID,
    man_article_id: &ManArticleID,
    content_id: &ContentID,
) -> Result<Slice<ContentBlock>> {
    get_man_content_blocks(board_id, man_article_id, content_id, 0, 0).await
}

pub async fn update_man_content_blocks(
    content_blocks: &[ContentBlock],
    update_nano_ts: NanoTS,
) -> Result<()> {
    let coll = MAN_CONTENT_BLOCK_C.get();
    utils::update_content_blocks(content_blocks, update_nano_ts, &coll).await
}
