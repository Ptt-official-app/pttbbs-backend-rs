use super::dbcs::{Lines, big5_to_utf8, dbcs_to_big5, rune};
use super::split_article_signature_comments_dbcs::split_article_signature_comments_dbcs;
use super::utils::{index, md5sum, split_once, trim_space};
use crate::gocompat::{Bytes, GoString, Slice};
use crate::types::Rune;

/// `T` is `Bytes` for an article in Big5 and `GoString` for one in UTF-8.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedContent<T> {
    pub content: Lines,
    pub content_prefix: Lines,
    pub content_md5: String,
    pub ip: GoString,
    pub host: GoString,
    pub bbs: GoString,
    pub signature_md5: String,
    pub signature_dbcs: T,
    pub comments_dbcs: T,
}

/// Where a signature says that an article comes from.
#[derive(Debug, Default, PartialEq)]
pub(super) struct SignatureSource {
    pub ip: GoString,
    pub host: GoString,
    pub bbs: GoString,
}

/// If the content still has the md5 `orig_content_md5`, only the comments are returned.
///
/// Assume:
/// 1. the content is with chars >= 32 and '\x1b', '\r', \n'
/// 2. the timestamp of the 1st-comments (around 10 comments, including the last-same-min comments) are within 1-year of the createTime.
/// 3. the timestamp of the rest of the comments are able to reverse-inferred from mtime. compared as stored as nano-ts.
/// 4. assuming no more than 60000 comments  (60 x 1000) in 1 minute.
pub fn parse_content(content_bytes: &[u8], orig_content_md5: &str) -> ParsedContent<Bytes> {
    let parts = split_article_signature_comments_dbcs(content_bytes);
    let comments_dbcs = parts.comments.map(<[u8]>::to_vec).into();

    let content_md5 = md5sum(parts.article);
    if content_md5 == orig_content_md5 {
        return ParsedContent {
            comments_dbcs,
            ..ParsedContent::default()
        };
    }

    let content = big5_to_utf8(dbcs_to_big5(parts.article));
    let (content, content_prefix) = parse_content_prefix(content);

    let signature = parts.signature.unwrap_or_default();
    let signature_utf8 = big5_to_utf8(dbcs_to_big5(signature));
    let source = parse_signature_ip_host_bbs(&signature_utf8);

    ParsedContent {
        content,
        content_prefix,
        content_md5,
        ip: source.ip,
        host: source.host,
        bbs: source.bbs,
        signature_md5: md5sum(signature),
        signature_dbcs: parts.signature.map(<[u8]>::to_vec).into(),
        comments_dbcs,
    }
}

/// Splits the header (owner, title and create time) from the content.
pub(super) fn parse_content_prefix(content: Lines) -> (Lines, Lines) {
    const HEADERS: [&str; 3] = ["作者: ", "標題: ", "時間: "];

    let has_prefix = content.len() >= HEADERS.len()
        && content.iter().zip(HEADERS).all(|(line, header)| {
            line.first()
                .is_some_and(|each| starts_with(each, header.as_bytes()))
        });
    if !has_prefix {
        return (content, Slice::nil());
    }

    // possibly blank line, should be considered as part of the prefix.
    let is_blank = content
        .get(HEADERS.len())
        .is_some_and(|line| is_blank(line));
    let mut prefix = content.into_vec();
    let content = prefix.split_off(HEADERS.len() + usize::from(is_blank));
    (content.into(), prefix.into())
}

fn starts_with(each: &Option<Rune>, text: &[u8]) -> bool {
    rune(each).utf8.as_bytes().starts_with(text)
}

fn is_blank(line: &[Option<Rune>]) -> bool {
    match line {
        [] => true,
        [each] => rune(each).utf8.is_empty(),
        _ => false,
    }
}

pub(super) fn parse_signature_ip_host_bbs(
    signature_utf8: &[Slice<Option<Rune>>],
) -> SignatureSource {
    let mut source = SignatureSource::default();

    let mut lines = signature_utf8;
    if lines.first().is_some_and(|line| is_blank(line)) {
        lines = &lines[1..];
    }
    if lines
        .first()
        .is_some_and(|line| rune(&line[0]).utf8 == "--")
    {
        lines = &lines[1..];
    }

    let Some(bbs) = lines.first().and_then(|line| first_text(line)) else {
        return source;
    };
    let Some(bbs) = bbs.strip_prefix("※ 發信站: ".as_bytes()) else {
        return source;
    };
    let Some(end) = index(bbs, b")") else {
        source.bbs = bbs.into();
        return source;
    };
    let (bbs, rest) = bbs.split_at(end + 1);
    source.bbs = trim_space(bbs).into();

    if let Some((_, from)) = split_once(rest, "來自: ".as_bytes()) {
        (source.ip, source.host) = parse_ip_host_bbs0(from);
        return source;
    }

    let Some(origin) = lines.get(1).and_then(|line| first_text(line)) else {
        return source;
    };
    if let Some(forward) = origin.strip_prefix("※ 轉錄者: ".as_bytes()) {
        if let Some(start) = index(forward, b"(")
            && let Some(end) = index(forward, b")")
        {
            let mut ip_list = forward[start + 1..end].split(|c| *c == b' ');
            source.ip = ip_list.next().unwrap_or_default().into();
            source.host = ip_list.next().unwrap_or_default().into();
        }
    } else if let Some(from) = origin.strip_prefix("◆ From: ".as_bytes()) {
        source.ip = from.into();
    }
    source
}

/// A line of a signature has one color, so all of it is expected to be in the first rune.
fn first_text(line: &[Option<Rune>]) -> Option<&[u8]> {
    if line.len() > 1 {
        tracing::warn!("a line of a signature has several colors: {line:?}");
    }
    line.first().map(|each| rune(each).utf8.as_bytes())
}

/// Splits `1.2.3.4 (臺灣)`.
pub(super) fn parse_ip_host_bbs0(text: &[u8]) -> (GoString, GoString) {
    let Some(ip_end) = index(text, b" (") else {
        return (trim_space(text).into(), GoString::default());
    };
    let host_end = index(text, b")").unwrap_or(text.len());
    let host = &text[ip_end + 2..host_end];
    (trim_space(&text[..ip_end]).into(), trim_space(host).into())
}
