use super::comment::parse_comments;
use super::consts::N_FIRST_COMMENTS;
use super::integrate_comments::integrate_comments;
use super::match_comment::match_comment;
use super::utils::{index_byte, md5sum};
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::Comment;
use crate::types::NanoTS;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FirstComments<'a> {
    /// Nil if the comments still have the md5 that was passed in. They and the last time are then
    /// in the database.
    pub first_comments: Slice<Comment>,
    pub first_comments_md5: String,
    pub the_rest_comments_dbcs: Option<&'a [u8]>,
}

pub async fn parse_first_comments<'a>(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
    owner_id: &UUserID,
    article_create_time: NanoTS,
    article_mtime: NanoTS,
    comments_dbcs: &'a [u8],
    orig_first_comments_md5: &str,
) -> Result<FirstComments<'a>> {
    let (first_comments_dbcs, the_rest_comments_dbcs) = split_first_comments(comments_dbcs);
    let first_comments_md5 = md5sum(first_comments_dbcs.unwrap_or_default());

    let mut first_comments = Slice::nil();
    if first_comments_md5 != orig_first_comments_md5 {
        let comments = parse_comments(
            owner_id,
            first_comments_dbcs.unwrap_or_default(),
            comments_dbcs,
        );
        (first_comments, _) = integrate_comments(
            bboard_id,
            article_id,
            comments,
            article_create_time,
            article_mtime,
            true,
            the_rest_comments_dbcs.is_none(),
        )
        .await?;
    }
    Ok(FirstComments {
        first_comments,
        first_comments_md5,
        the_rest_comments_dbcs,
    })
}

/// The first [`N_FIRST_COMMENTS`] comments with their replies, and the rest.
pub(super) fn split_first_comments(comments_dbcs: &[u8]) -> (Option<&[u8]>, Option<&[u8]>) {
    let mut rest = comments_dbcs;
    let mut n_comments = 0;
    while n_comments < N_FIRST_COMMENTS
        && let Some(idx_new_line) = index_byte(rest, b'\n')
    {
        n_comments += 1;
        rest = &rest[idx_new_line..];
        let Some(next_comment_idx) = match_comment(rest) else {
            break;
        };
        rest = &rest[next_comment_idx..];
    }

    let mut n_bytes = comments_dbcs.len() - rest.len();
    if n_comments < N_FIRST_COMMENTS {
        n_bytes = comments_dbcs.len();
    }
    // The last comment keeps its newline.
    if comments_dbcs.get(n_bytes) == Some(&b'\n') {
        n_bytes += 1;
    }

    let (first_comments, the_rest) = comments_dbcs.split_at(n_bytes);
    (
        Some(first_comments).filter(|text| !text.is_empty()),
        Some(the_rest).filter(|text| !text.is_empty()),
    )
}
