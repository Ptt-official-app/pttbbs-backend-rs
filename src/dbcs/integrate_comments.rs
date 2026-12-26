use super::edit_distance::calc_ed_blocks;
use super::infer_timestamp::infer_timestamp;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::schema::{Comment, CommentMD5, get_all_comment_md5s};
use crate::types::NanoTS;

/// Compares the comments of an article with the stored ones. Returns the new comments with their
/// times, and the comments to delete.
pub async fn integrate_comments(
    board_id: &BBoardID,
    article_id: &ArticleID,
    comments: Slice<Comment>,
    article_create_time: NanoTS,
    article_mtime: NanoTS,
    is_forward_only: bool,
    is_last_align_end_nano_ts: bool,
) -> Result<(Slice<Comment>, Slice<CommentMD5>)> {
    let orig_comments = get_all_comment_md5s(board_id, article_id).await?;
    let mut ed_blocks = calc_ed_blocks(comments, orig_comments, article_create_time, article_mtime);
    let n_blocks = infer_timestamp(
        &mut ed_blocks,
        is_forward_only,
        is_last_align_end_nano_ts,
        article_create_time,
    );

    let mut new_comments = Slice::nil();
    let mut to_delete_comments = Slice::nil();
    for block in ed_blocks.into_iter().take(n_blocks) {
        for mut comment in block
            .new_comments
            .into_iter()
            .filter_map(|each| each.new_comment)
        {
            comment.bboard_id = board_id.clone();
            comment.article_id = article_id.clone();
            new_comments.push(*comment);
        }
        if is_forward_only {
            continue;
        }
        for comment in block
            .orig_comments
            .into_iter()
            .filter_map(|each| each.orig_comment)
        {
            to_delete_comments.push(*comment);
        }
    }
    Ok((new_comments, to_delete_comments))
}
