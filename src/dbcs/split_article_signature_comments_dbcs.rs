use super::match_comment::match_comment;
use super::utils::{index, split_line};

/// ※ 發信站: with the newline before it. A forwarded article has no `--` line above it.
pub const MATCH_SIGNATURE_INIT: &[u8] = b"\n\xa1\xb0 \xb5o\xabH\xaf\xb8: ";

/// ), 來自:
pub const MATCH_SIGNATURE_FROM: &[u8] = b"), \xa8\xd3\xa6\xdb: ";

/// ◆ From:
pub const MATCH_SIGNATURE_FROM_OLD: &[u8] = b"\xa1\xbb From: ";

/// ※ 轉錄者:
pub const MATCH_SIGNATURE_FORWARD: &[u8] = b"\xa1\xb0 \xc2\xe0\xbf\xfd\xaa\xcc: ";

/// ※ 文章網址:
pub const MATCH_SIGNATURE_URL: &[u8] = b"\xa1\xb0 \xa4\xe5\xb3\xb9\xba\xf4\xa7}: ";

/// The parts of the content of an article. What the content does not have is `None`.
#[derive(Debug, PartialEq)]
pub(super) struct ArticleParts<'a> {
    pub article: &'a [u8],
    pub signature: Option<&'a [u8]>,
    pub comments: Option<&'a [u8]>,
}

/// 在 edit 之後, 整個 content 有可能會被擾亂.
/// 我們只能盡可能的根據得到的資訊來決定是否是屬於 signature 或是 comments.
///
/// rules:
/// 1. 整個 content 只會被分成 3 種可能: article / bbs-signature / comments
/// 2. bbs-signature 辨識方式: 最後 1 個 ※  發信站:
/// 3. comments 辨識方式: 符合顏色的推/噓/→
/// 4. 如果有 bbs-signature, comments 一定是在 bbs-signature 之後.
/// 5. 一旦出現 comments, 之後的 content 都會是 comments 或 reply.
pub(super) fn split_article_signature_comments_dbcs(content: &[u8]) -> ArticleParts<'_> {
    split_parts(
        content,
        &try_get_simple_signature_idxes(content),
        is_simple_signature_with_from,
        match_comment,
    )
}

/// `signature_len` is the length of the signature that a text starts with.
pub(super) fn split_parts<'a>(
    content: &'a [u8],
    signature_idxes: &[usize],
    signature_len: fn(&[u8]) -> Option<usize>,
    match_comment: fn(&[u8]) -> Option<usize>,
) -> ArticleParts<'a> {
    for &idx in signature_idxes.iter().rev() {
        let (article, rest) = content.split_at(idx);
        if let Some(len) = signature_len(rest) {
            let (signature, comments) = rest.split_at(len);
            return ArticleParts {
                article,
                signature: Some(signature),
                comments: Some(comments).filter(|text| !text.is_empty()),
            };
        }
    }

    let (article, comments) = content.split_at(match_comment(content).unwrap_or(content.len()));
    ArticleParts {
        article,
        signature: None,
        comments: Some(comments).filter(|text| !text.is_empty()),
    }
}

pub(super) fn try_get_simple_signature_idxes(content: &[u8]) -> Vec<usize> {
    signature_idxes(content, MATCH_SIGNATURE_INIT)
}

/// Where the signatures start, with the `--` line above them.
pub(super) fn signature_idxes(content: &[u8], signature_init: &[u8]) -> Vec<usize> {
    let mut idxes = Vec::new();
    let mut offset = 0;
    while let Some(idx) = index(&content[offset..], signature_init) {
        // The text of the previous match is not looked at again.
        let before = &content[offset..offset + idx];
        let separators: [&[u8]; 4] = [b"\r\n--\r", b"\n--\r", b"\n--", b"\r"];
        let separator = separators
            .iter()
            .find(|separator| before.ends_with(separator));
        idxes.push(offset + idx - separator.map_or(0, |separator| separator.len()));
        offset += idx + signature_init.len();
    }
    idxes
}

/// The length of the newline or the `--` line at the start of a signature.
pub(super) fn separator_len(content: &[u8]) -> usize {
    let separators: [&[u8]; 5] = [b"\r\n--\r\n", b"\n--\r\n", b"\n--\n", b"\r\n", b"\n"];
    let separator = separators
        .iter()
        .find(|separator| content.starts_with(separator));
    separator.map_or(0, |separator| separator.len())
}

/// The length of the signature that the content starts with, if there is a valid one.
///
/// A line that a signature needs but that has no newline does not count for the length, so it
/// becomes the start of the comments.
pub(super) fn is_simple_signature_with_from(content: &[u8]) -> Option<usize> {
    let start = separator_len(content);
    let content = &content[start..];

    let (first_line, _) = split_line(content);
    let first_len = terminated_len(first_line).unwrap_or(0);
    // A first line without a newline is looked at again as the second one.
    let rest = &content[first_len..];
    if index(first_line, MATCH_SIGNATURE_FROM).is_some() {
        return Some(start + first_len + simple_signature_with_from_range(rest));
    }

    let (second_line, _) = split_line(rest);
    let is_signature = second_line.starts_with(MATCH_SIGNATURE_FROM_OLD)
        || second_line.starts_with(MATCH_SIGNATURE_FORWARD);
    is_signature.then(|| start + first_len + terminated_len(second_line).unwrap_or(0))
}

/// The length of a line that ends with a newline.
fn terminated_len(line: &[u8]) -> Option<usize> {
    line.ends_with(b"\n").then_some(line.len())
}

/// The length of the line ※ 文章網址: https://www.ptt.cc/bbs
fn simple_signature_with_from_range(content: &[u8]) -> usize {
    if !content.starts_with(MATCH_SIGNATURE_URL) {
        return 0;
    }
    terminated_len(split_line(content).0).unwrap_or(0)
}
