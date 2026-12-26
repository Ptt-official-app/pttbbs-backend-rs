use super::consts::N_LINES_PER_CONTENT_BLOCK;
use super::dbcs::Lines;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::schema::ContentBlock;
use crate::types::{ContentID, NanoTS, to_content_id};

pub fn parse_content_blocks(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content: Lines,
    content_md5: &str,
    update_nano_ts: NanoTS,
) -> (ContentID, Slice<ContentBlock>) {
    if content.is_empty() {
        return (ContentID::default(), Slice::nil());
    }

    let content_id = to_content_id(update_nano_ts, content_md5);
    let n_blocks = content.len().div_ceil(N_LINES_PER_CONTENT_BLOCK);
    let mut lines = content.into_iter();
    let content_blocks = (0..n_blocks)
        .map(|idx| ContentBlock {
            bboard_id: board_id.clone(),
            article_id: article_id.clone(),
            content_id: content_id.clone(),
            idx: idx as isize,
            content: lines.by_ref().take(N_LINES_PER_CONTENT_BLOCK).collect(),
            update_nano_ts,
            ..ContentBlock::default()
        })
        .collect();
    (content_id, content_blocks)
}
