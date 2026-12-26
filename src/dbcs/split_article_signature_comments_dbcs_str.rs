use super::match_comment_str::match_comment_str;
use super::split_article_signature_comments_dbcs::{
    ArticleParts, separator_len, signature_idxes, split_parts,
};
use super::utils::{index, split_line};

pub const MATCH_SIGNATURE_INIT_STR: &str = "\n※ 發信站:";

pub const MATCH_SIGNATURE_FROM_STR: &str = "), 來自: ";

pub const MATCH_SIGNATURE_FROM_OLD_STR: &str = "◆ From: ";

pub const MATCH_SIGNATURE_FORWARD_STR: &str = "※ 轉錄者: ";

pub const MATCH_SIGNATURE_URL_STR: &str = "※ 文章網址: ";

/// The split of a Big5 article, for UTF-8.
pub(super) fn split_article_signature_comments_dbcs_str(content: &[u8]) -> ArticleParts<'_> {
    split_parts(
        content,
        &try_get_simple_signature_idxes_str(content),
        is_simple_signature_with_from_str,
        match_comment_str,
    )
}

pub(super) fn try_get_simple_signature_idxes_str(content: &[u8]) -> Vec<usize> {
    signature_idxes(content, MATCH_SIGNATURE_INIT_STR.as_bytes())
}

/// The length of the signature that the content starts with, if there is a valid one. Unlike with
/// Big5, the first line may end without a newline.
pub(super) fn is_simple_signature_with_from_str(content: &[u8]) -> Option<usize> {
    let start = separator_len(content);
    let (first_line, rest) = split_line(&content[start..]);
    if index(first_line, MATCH_SIGNATURE_FROM_STR.as_bytes()).is_some() {
        return Some(start + first_line.len() + simple_signature_with_from_range_str(rest));
    }

    let (second_line, _) = split_line(rest);
    let is_signature = second_line.starts_with(MATCH_SIGNATURE_FROM_OLD_STR.as_bytes())
        || second_line.starts_with(MATCH_SIGNATURE_FORWARD_STR.as_bytes());
    let second_len = if second_line.ends_with(b"\n") {
        second_line.len()
    } else {
        0
    };
    is_signature.then_some(start + first_line.len() + second_len)
}

/// The length of the line ※ 文章網址: https://www.ptt.cc/bbs
fn simple_signature_with_from_range_str(content: &[u8]) -> usize {
    if !content.starts_with(MATCH_SIGNATURE_URL_STR.as_bytes()) {
        return 0;
    }
    split_line(content).0.len()
}
