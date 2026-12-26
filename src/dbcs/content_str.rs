use super::content::{
    ParsedContent, SignatureSource, parse_content_prefix, parse_signature_ip_host_bbs,
};
use super::dbcs_utf8::dbcs_to_utf8;
use super::split_article_signature_comments_dbcs_str::split_article_signature_comments_dbcs_str;
use super::utils::{md5sum, split_once};
use crate::gocompat::GoString;

/// [`parse_content`](super::parse_content) for UTF-8. Without `is_split`, all of the text is
/// content.
pub fn parse_content_str(
    content_str: &[u8],
    orig_content_md5: &str,
    is_split: bool,
) -> ParsedContent<GoString> {
    let content_str = replace_crlf(content_str);
    let mut parsed = ParsedContent::default();
    let mut content_dbcs = content_str.as_slice();
    let mut signature_dbcs = &[][..];
    if is_split {
        let parts = split_article_signature_comments_dbcs_str(&content_str);
        content_dbcs = parts.article;
        signature_dbcs = parts.signature.unwrap_or_default();
        parsed.comments_dbcs = parts.comments.unwrap_or_default().into();
    }

    let content_md5 = md5sum(content_dbcs);
    if content_md5 == orig_content_md5 {
        return parsed;
    }
    parsed.content_md5 = content_md5;
    parsed.content = dbcs_to_utf8(content_dbcs);

    if is_split {
        let signature_utf8 = dbcs_to_utf8(signature_dbcs);
        let SignatureSource { ip, host, bbs } = parse_signature_ip_host_bbs(&signature_utf8);
        parsed.ip = ip;
        parsed.host = host;
        parsed.bbs = bbs;
        parsed.signature_md5 = md5sum(signature_dbcs);
        parsed.signature_dbcs = signature_dbcs.into();
        (parsed.content, parsed.content_prefix) = parse_content_prefix(parsed.content);
    }
    parsed
}

fn replace_crlf(text: &[u8]) -> Vec<u8> {
    let mut replaced = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = split_once(rest, b"\r\n") {
        replaced.extend_from_slice(before);
        replaced.push(b'\n');
        rest = after;
    }
    replaced.extend_from_slice(rest);
    replaced
}
