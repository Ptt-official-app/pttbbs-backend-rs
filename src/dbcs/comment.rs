use std::sync::LazyLock;

use regex::bytes::Regex;

use super::consts::*;
use super::dbcs::{big5_to_utf8, dbcs_to_big5, dbcs_to_big5_purify_color, utf8_to_dbcs};
use super::match_comment::*;
use super::utils::{index_byte, md5sum, split_once, trim_space};
use crate::gocompat::{Bytes, GoString, Slice};
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::{
    COMMENT_TYPE_BOO, COMMENT_TYPE_COMMENT, COMMENT_TYPE_DELETED, COMMENT_TYPE_EDIT,
    COMMENT_TYPE_FORWARD, COMMENT_TYPE_RECOMMEND, COMMENT_TYPE_REPLY,
};
use crate::schema::Comment;
use crate::types::{self, NanoTS, date_year_time_str_to_time, time_to_nano_ts, to_comment_id};

/// Splits the comments of an article and the replies between them, and parses each one.
///
/// 有可能 reply-edit-info (編輯) 不在 `comments_dbcs` 裡,
/// 但是會在 `all_comments_dbcs` 裡 (first comments).
///
/// The ids of the board and the article are not set, nor the comment id and the times of a comment
/// other than an edit.
pub fn parse_comments(
    owner_id: &UUserID,
    comments_dbcs: &[u8],
    all_comments_dbcs: &[u8],
) -> Slice<Comment> {
    let mut comments = Slice::nil();
    let mut push = |comment: Option<Comment>| comment.into_iter().for_each(|c| comments.push(c));

    let mut rest = comments_dbcs;
    let mut all_rest = all_comments_dbcs;
    let skip = |text: &mut &[u8], all: &mut &[u8], len: usize| {
        *text = &text[len..];
        *all = &all[len..];
    };

    let reply_len = match_comment(rest).unwrap_or(rest.len());
    push(parse_reply(&rest[..reply_len], all_rest, owner_id));
    skip(&mut rest, &mut all_rest, reply_len);

    // Every round starts at a comment.
    while let Some(new_line) = index_byte(rest, b'\n') {
        push(Some(parse_comment(&rest[..new_line])));
        skip(&mut rest, &mut all_rest, new_line);

        // Whatever comes before the next comment, after the newline, is a reply.
        let reply_end = match_comment(rest).unwrap_or(rest.len());
        push(parse_reply(&rest[1..reply_end], &all_rest[1..], owner_id));
        skip(&mut rest, &mut all_rest, reply_end);
    }

    if !rest.is_empty() {
        push(Some(parse_comment(rest)));
    }
    comments
}

/// `comment_dbcs` is one line.
pub(super) fn parse_comment(comment_dbcs: &[u8]) -> Comment {
    let (the_type, text) = match_comment_type(comment_dbcs);
    let mut comment = match the_type {
        COMMENT_TYPE_EDIT => parse_comment_edit(text),
        COMMENT_TYPE_FORWARD => parse_comment_forward(text),
        COMMENT_TYPE_DELETED => parse_comment_deleted(text),
        _ => parse_comment_default(text),
    };
    comment.the_type = the_type;
    comment.md5 = md5sum(comment_dbcs);
    comment.dbcs = comment_dbcs.into();
    comment.clean_comment();
    if the_type == COMMENT_TYPE_EDIT {
        set_edit_time(&mut comment);
    }
    comment
}

fn parse_comment_edit(text: &[u8]) -> Comment {
    let (owner, rest) = split_once(text, b" ").unwrap_or((b"", text));
    let (ip, host, the_date) = parse_comment_edit_ip_create_time(rest);
    Comment {
        owner: owner.into(),
        ip,
        host,
        the_date,
        ..Comment::default()
    }
}

/// The date of an edit has all the parts of a time, unlike that of the other comments.
fn set_edit_time(comment: &mut Comment) {
    if let Some(create_time) = parse_edit_time(comment.the_date.as_bytes()) {
        comment.create_time = create_time;
        comment.inferred_create_time = create_time;
        comment.sort_time = create_time;
        comment.comment_id = to_comment_id(create_time, &comment.md5);
    }
}

fn parse_edit_time(the_date: &[u8]) -> Option<NanoTS> {
    let the_date = str::from_utf8(the_date).ok()?;
    date_year_time_str_to_time(the_date)
        .ok()
        .map(time_to_nano_ts)
}

/// The ip, the host and the date.
pub(super) fn parse_comment_edit_ip_create_time(text: &[u8]) -> (GoString, GoString, GoString) {
    let nothing = GoString::default;
    if !text.starts_with(b"(") {
        // Old: 來自: 1.2.3.4        (10/03 14:42)
        let Some((_, mut rest)) = split_once(text, MATCH_COMMENT_EDIT_FROM_BYTES) else {
            return (nothing(), nothing(), nothing());
        };
        let mut ip = nothing();
        if let Some(end) = rest.iter().position(|c| matches!(c, b' ' | b'(')) {
            ip = rest[..end].into();
            rest = &rest[end..];
        }
        let the_date = split_once(rest, b"(")
            .and_then(|(_, rest)| split_once(rest, b")"))
            .map_or(nothing(), |(the_date, _)| the_date.into());
        return (ip, nothing(), the_date);
    }

    // (1.2.3.4 臺灣), 03/21/2021 03:04:47
    let Some(end) = index_byte(text, b')').filter(|end| text.len() >= end + 3) else {
        return (nothing(), nothing(), nothing());
    };
    let ip_list: Vec<&[u8]> = text[1..end].split(|c| *c == b' ').collect();
    let host = match ip_list[..] {
        [_, host] => types::big5_to_utf8(host).into(),
        _ => nothing(),
    };
    let the_date = trim_space(&text[end + 3..]);
    (ip_list[0].into(), host, the_date.into())
}

fn parse_comment_forward(text: &[u8]) -> Comment {
    let (owner, rest) = split_at_escape(text).unwrap_or_default();
    let (content_dbcs, rest) = parse_comment_forward_content(rest).unwrap_or_default();
    let the_date = rest
        .iter()
        .position(u8::is_ascii_digit)
        .map_or(GoString::default(), |idx| trim_space(&rest[idx..]).into());
    Comment {
        owner: trim_space(owner).into(),
        content: big5_to_utf8(dbcs_to_big5(content_dbcs)),
        the_date,
        ..Comment::default()
    }
}

fn split_at_escape(text: &[u8]) -> Option<(&[u8], &[u8])> {
    index_byte(text, b'\x1b').map(|idx| text.split_at(idx))
}

pub(super) fn parse_comment_forward_content(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let text = text.strip_prefix(MATCH_COMMENT_FORWARD_BYTES)?;
    // the board prefix is optional (hidden boards omit it).
    let text = text
        .strip_prefix(MATCH_COMMENT_FORWARD_BOARD_BYTES)
        .unwrap_or(text);
    split_at_escape(text)
}

/// (abcd 刪除 abcd 的推文: 誤植)
/// `\x1b[1;30m(abcd \xa7R\xb0\xa3 abcd \xaa\xba\xb1\xc0\xa4\xe5: \xbb~\xb4\xd3)\x1b[m`
///
/// `text` starts after the parenthesis. The owner is the second name, the one of the comment that
/// was deleted.
fn parse_comment_deleted(text: &[u8]) -> Comment {
    let owner = split_once(text, MATCH_COMMENT_DELETED_INFIX0)
        .and_then(|(_, rest)| split_once(rest, b" "))
        .map_or(&b""[..], |(owner, _)| owner);
    let content_dbcs =
        split_once(text, MATCH_COMMENT_DELETED_POSTFIX).map_or(text, |(text, _)| text);
    Comment {
        owner: owner.into(),
        content: big5_to_utf8(dbcs_to_big5(content_dbcs)),
        ..Comment::default()
    }
}

fn parse_comment_default(text: &[u8]) -> Comment {
    // Between the owner and the content is `\x1b[m\x1b[33m`.
    const COLORS_LEN: usize = 8;

    let (owner, rest) = split_at_escape(text).unwrap_or_default();
    let rest = rest.get(COLORS_LEN..).unwrap_or_default();
    let (content_dbcs, rest) = parse_comment_content(rest);
    let (ip, the_date) = parse_comment_default_ip_create_time(rest);
    Comment {
        owner: trim_space(owner).into(),
        content: big5_to_utf8(dbcs_to_big5(content_dbcs)),
        ip,
        the_date,
        ..Comment::default()
    }
}

/// The content between the colon at the start and the next color, and what follows that color.
pub(super) fn parse_comment_content(text: &[u8]) -> (&[u8], &[u8]) {
    let (content, rest) = match split_at_escape(text) {
        Some(parts) => parts,
        None => return (text.get(1..).unwrap_or_default(), b""),
    };
    let content = content.get(1..).unwrap_or_default();
    let content = content.strip_prefix(b" ").unwrap_or(content);
    let rest = split_once(rest, b"m").map_or(&b""[..], |(_, rest)| rest);
    (content, rest)
}

/// The ip and the date.
pub(super) fn parse_comment_default_ip_create_time(text: &[u8]) -> (GoString, GoString) {
    // Old: 推 1.2.3.4 MM/DD
    if let Some((_, after)) = split_once(text, b"\xb1\xc0") {
        let postfix = types::big5_to_utf8(after);
        let parts: Vec<&str> = postfix.trim().split(' ').collect();
        let [ip, the_date] = parts[..] else {
            return (GoString::default(), GoString::default());
        };
        let the_date = the_date.as_bytes();
        let the_date = &the_date[..the_date.len().min(LEN_OLD_RECOMMEND_DATE)];
        return (ip.into(), the_date.into());
    }

    // New: MM/DD HH:mm, with or without an ip before it
    let purified = dbcs_to_big5_purify_color(text);
    let the_date = trim_space(&purified);
    if the_date.len() > LEN_RECOMMEND_DATE
        && let Some((ip, the_date)) = split_once(the_date, b" ")
    {
        return (ip.into(), the_date.into());
    }
    (GoString::default(), the_date.into())
}

/// [`MATCH_COMMENT_EDIT_BYTES`]. Every reply searches the rest of the article for it, and its first
/// byte also starts the punctuation of Big5, so a search for that byte stops too often. The search
/// of a fixed text by `regex` looks for rarer bytes.
static EDIT_LINE: LazyLock<Regex> = LazyLock::new(|| {
    let bytes = MATCH_COMMENT_EDIT_BYTES.iter();
    let escaped: String = bytes.map(|byte| format!("\\x{byte:02x}")).collect();
    Regex::new(&format!("(?-u){escaped}")).expect("the pattern is valid")
});

/// What an edit line says about the replies before it.
#[derive(Debug, Default, PartialEq)]
pub(super) struct ReplyEdit {
    pub user_id: GoString,
    pub nano_ts: NanoTS,
    pub date_time: GoString,
    pub ip: GoString,
    pub host: GoString,
}

/// `edit_dbcs` is the text that has the edit line of the reply somewhere.
pub(super) fn parse_reply(
    reply_dbcs: &[u8],
    edit_dbcs: &[u8],
    owner_id: &UUserID,
) -> Option<Comment> {
    let orig_reply_dbcs = reply_dbcs.strip_suffix(b"\n").unwrap_or(reply_dbcs);
    let reply_dbcs = orig_reply_dbcs
        .strip_suffix(b"\r")
        .unwrap_or(orig_reply_dbcs);
    if reply_dbcs.is_empty() {
        return None;
    }

    let edit = parse_reply_user_ip_host(edit_dbcs).unwrap_or_default();
    let owner = if edit.user_id.is_empty() {
        owner_id.0.as_str().into()
    } else {
        edit.user_id
    };
    let mut reply = Comment {
        the_type: COMMENT_TYPE_REPLY,
        owner,
        content: big5_to_utf8(dbcs_to_big5(reply_dbcs)),
        ip: edit.ip,
        host: edit.host,
        md5: md5sum(orig_reply_dbcs),
        create_time: edit.nano_ts,
        edit_nano_ts: edit.nano_ts,
        dbcs: orig_reply_dbcs.into(),
        the_date: edit.date_time,
        ..Comment::default()
    };
    reply.clean_reply();
    (!reply.content.is_empty()).then_some(reply)
}

/// ※ 編輯: abcd (1.2.3.4 臺灣), 03/21/2021 03:04:47
pub(super) fn parse_reply_user_ip_host(edit_dbcs: &[u8]) -> Option<ReplyEdit> {
    let edit = EDIT_LINE.find(edit_dbcs)?;
    let rest = &edit_dbcs[edit.end()..];
    let (user_id, rest) = split_once(rest, b"(")?;
    let (_, user_id) = user_id.split_last()?;

    let (ip_host, _) = split_once(rest, b")")?;
    let rest = &rest[ip_host.len()..];
    let ip_host = types::big5_to_utf8(ip_host);
    let mut ip_host = ip_host.split(' ');

    let (_, rest) = split_once(rest, b", ")?;
    let date_time = rest.get(..LEN_EDIT_DATE_TIME)?;
    Some(ReplyEdit {
        user_id: user_id.into(),
        nano_ts: parse_edit_time(date_time).unwrap_or_default(),
        date_time: date_time.into(),
        ip: ip_host.next().unwrap_or_default().into(),
        host: ip_host.next().unwrap_or_default().into(),
    })
}

/// Sets `dbcs` from the other fields. Keeps the converted bytes in the runes of the content.
pub fn comment_utf8_to_dbcs(c: &mut Comment) {
    let content = join_lines(&utf8_to_dbcs(&mut c.content));
    c.dbcs = match c.the_type {
        COMMENT_TYPE_RECOMMEND => basic_dbcs(c, &content, MATCH_COMMENT_RECOMMEND_BYTES),
        COMMENT_TYPE_BOO => basic_dbcs(c, &content, MATCH_COMMENT_BOO_BYTES),
        COMMENT_TYPE_COMMENT => basic_dbcs(c, &content, MATCH_COMMENT_ARROW_BYTES),
        COMMENT_TYPE_REPLY => content,
        COMMENT_TYPE_EDIT => {
            let create_time = c.create_time.to_time4().cdatelite();
            concat(&[
                MATCH_COMMENT_EDIT_BYTES,
                c.owner.as_bytes(),
                b" (",
                c.ip.as_bytes(),
                b" ",
                c.host.as_bytes(),
                b"), ",
                create_time.as_bytes(),
            ])
        }
        COMMENT_TYPE_FORWARD => {
            let board_prefix = if *content == *MATCH_COMMENT_FORWARD_HIDDEN_BYTES {
                b""
            } else {
                MATCH_COMMENT_FORWARD_BOARD_BYTES
            };
            concat(&[
                MATCH_COMMENT_FORWARD_PREFIX,
                c.owner.as_bytes(),
                MATCH_COMMENT_FORWARD_BYTES,
                board_prefix,
                &content,
            ])
        }
        COMMENT_TYPE_DELETED => concat(&[
            MATCH_COMMENT_DELETED_PREFIX,
            &content,
            MATCH_COMMENT_DELETED_POSTFIX,
        ]),
        _ => return,
    };
}

/// `bytes.Join`, which returns nil for a single empty line.
fn join_lines(lines: &[Bytes]) -> Bytes {
    match lines {
        [line] if line.is_empty() => Bytes::nil(),
        _ => {
            let lines: Vec<&[u8]> = lines.iter().map(|line| &line[..]).collect();
            lines.join(&b'\n').into()
        }
    }
}

fn concat(parts: &[&[u8]]) -> Bytes {
    parts.concat().into()
}

fn basic_dbcs(c: &Comment, content: &[u8], prefix: &[u8]) -> Bytes {
    concat(&[prefix, c.owner.as_bytes(), MATCH_COMMENT_INFIX, content])
}
