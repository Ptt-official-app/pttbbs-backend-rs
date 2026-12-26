use super::content_block_utils as utils;
use super::*;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::{ContentID, NanoTS, Rune};

pub static CONTENT_BLOCK_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ContentBlock {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub content_id: ContentID => ContentID bson: "Cid";
        pub idx: isize => Idx bson: "idx";
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";

        pub content: Slice<Slice<Option<Rune>>> => Content bson: "content";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ContentBlockQuery {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub content_id: ContentID => ContentID bson: "Cid";
        pub idx: isize => Idx bson: "idx";
    }
}

pub const CONTENT_BLOCK_BBOARD_ID_B: &str = "bid";
pub const CONTENT_BLOCK_ARTICLE_ID_B: &str = "aid";
pub const CONTENT_BLOCK_CONTENT_ID_B: &str = "Cid";
pub const CONTENT_BLOCK_IDX_B: &str = "idx";
pub const CONTENT_BLOCK_IS_DELETED_B: &str = "deleted";

pub const CONTENT_BLOCK_CONTENT_B: &str = "content";
pub const CONTENT_BLOCK_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub(super) fn assert_content_block_fields() -> Result<()> {
    assert_fields::<ContentBlock, ContentBlockQuery>()
}

/// Err: `db::ERR_NO_DOCUMENTS`
pub async fn get_content_block(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content_id: &ContentID,
    idx: isize,
) -> Result<ContentBlock> {
    let coll = CONTENT_BLOCK_C.get();
    utils::get_content_block(board_id, article_id, content_id, idx, &coll).await
}

pub async fn get_content_blocks(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content_id: &ContentID,
    start_idx: isize,
    n: i64,
) -> Result<Slice<ContentBlock>> {
    let coll = CONTENT_BLOCK_C.get();
    utils::get_content_blocks(board_id, article_id, content_id, start_idx, n, &coll).await
}

pub async fn get_all_content_blocks(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content_id: &ContentID,
) -> Result<Slice<ContentBlock>> {
    get_content_blocks(board_id, article_id, content_id, 0, 0).await
}

pub async fn update_content_blocks(
    content_blocks: &[ContentBlock],
    update_nano_ts: NanoTS,
) -> Result<()> {
    utils::update_content_blocks(content_blocks, update_nano_ts, &CONTENT_BLOCK_C.get()).await
}
