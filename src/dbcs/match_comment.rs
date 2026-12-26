use super::utils::{index, index_byte};
use crate::pttbbs::ptttype::{
    COMMENT_TYPE_BOO, COMMENT_TYPE_COMMENT, COMMENT_TYPE_DELETED, COMMENT_TYPE_EDIT,
    COMMENT_TYPE_FORWARD, COMMENT_TYPE_RECOMMEND, COMMENT_TYPE_UNKNOWN, CommentType,
};

/// 推: `\x1b[1;37m\xb1\xc0 \x1b[33mabcd   \x1b[m\x1b[33m: 77777777      \x1b[m 03/18 12:07`
pub const MATCH_COMMENT_RECOMMEND_BYTES: &[u8] = b"\x1b[1;37m\xb1\xc0 \x1b[33m";

/// 噓: `\x1b[1;31m\xbcN \x1b[33mabcd  \x1b[m\x1b[33m: \xb0\xa3\xabD....  \x1b[m 03/18 18:13`
pub const MATCH_COMMENT_BOO_BYTES: &[u8] = b"\x1b[1;31m\xbcN \x1b[33m";

/// →: `\x1b[1;31m\xa1\xf7 \x1b[33mabcd     \x1b[m\x1b[33m: 7777777777      \x1b[m 03/18 12:07`
pub const MATCH_COMMENT_ARROW_BYTES: &[u8] = b"\x1b[1;31m\xa1\xf7 \x1b[33m";

pub const MATCH_COMMENT_INFIX: &[u8] = b"\x1b[m\x1b[33m:";

/// ※ 編輯: abcd (1.2.3.4 臺灣), 03/21/2021 03:04:47
pub const MATCH_COMMENT_EDIT_BYTES: &[u8] = b"\xa1\xb0 \xbds\xbf\xe8: ";

/// 來自:
pub const MATCH_COMMENT_EDIT_FROM_BYTES: &[u8] = b"\xa8\xd3\xa6\xdb: ";

/// ※ abcde:轉錄至看板 SYSOP
/// `\xa1\xb0 \x1b[1;32mabcd\x1b[0;32m:\xc2\xe0\xbf\xfd\xa6\xdc\xac\xdd\xaaO Mavericks\x1b[m   03/18 12:07`
///
/// ※ abcd:轉錄至某隱形看板
/// `\xa1\xb0 \x1b[1;32mabcd\x1b[0;32m:\xc2\xe0\xbf\xfd\xa6\xdc\xacY\xc1\xf4\xa7\xce\xac\xdd\xaaO\x1b[m   01/29 02:39`
pub const MATCH_COMMENT_FORWARD_BYTES: &[u8] = b"\x1b[0;32m:\xc2\xe0\xbf\xfd\xa6\xdc";
pub const MATCH_COMMENT_FORWARD_BOARD_BYTES: &[u8] = b"\xac\xdd\xaaO ";

pub const MATCH_COMMENT_FORWARD_PREFIX: &[u8] = b"\xa1\xb0 \x1b[1;32m";

pub const MATCH_COMMENT_FORWARD_HIDDEN_BYTES: &[u8] = b"\xacY\xc1\xf4\xa7\xce\xac\xdd\xaaO";

/// (abcd 刪除 abcd 的推文: 誤植)
/// `\x1b[1;30m(abcd \xa7R\xb0\xa3 abcd \xaa\xba\xb1\xc0\xa4\xe5: \xbb~\xb4\xd3)\x1b[m`
pub const MATCH_COMMENT_DELETED_PREFIX: &[u8] = b"\x1b[1;30m(";
pub const MATCH_COMMENT_DELETED_INFIX0: &[u8] = b" \xa7R\xb0\xa3 ";
pub const MATCH_COMMENT_DELETED_INFIX1: &[u8] = b" \xaa\xba\xb1\xc0\xa4\xe5: ";
pub const MATCH_COMMENT_DELETED_POSTFIX: &[u8] = b")\x1b[m";

/// ※
pub const MATCH_COMMENT_GREEN_PREFIX: &[u8] = b"\xa1\xb0 ";

/// The texts that mark the comments, in one encoding.
pub(super) struct CommentPatterns {
    pub recommend: &'static [u8],
    pub boo: &'static [u8],
    pub arrow: &'static [u8],
    pub edit: &'static [u8],
    pub forward: &'static [u8],
    pub forward_prefix: &'static [u8],
    pub deleted_prefix: &'static [u8],
    pub deleted_infix0: &'static [u8],
    pub deleted_infix1: &'static [u8],
    pub green_prefix: &'static [u8],
}

const BIG5_PATTERNS: CommentPatterns = CommentPatterns {
    recommend: MATCH_COMMENT_RECOMMEND_BYTES,
    boo: MATCH_COMMENT_BOO_BYTES,
    arrow: MATCH_COMMENT_ARROW_BYTES,
    edit: MATCH_COMMENT_EDIT_BYTES,
    forward: MATCH_COMMENT_FORWARD_BYTES,
    forward_prefix: MATCH_COMMENT_FORWARD_PREFIX,
    deleted_prefix: MATCH_COMMENT_DELETED_PREFIX,
    deleted_infix0: MATCH_COMMENT_DELETED_INFIX0,
    deleted_infix1: MATCH_COMMENT_DELETED_INFIX1,
    green_prefix: MATCH_COMMENT_GREEN_PREFIX,
};

/// The offset of the first line that starts with a comment.
pub fn match_comment(content: &[u8]) -> Option<usize> {
    BIG5_PATTERNS.first_comment(content)
}

/// The type of the comment at the start of a line, and the line without the mark of the type.
/// A line without a comment is returned as it is.
pub fn match_comment_type(comment_dbcs: &[u8]) -> (CommentType, &[u8]) {
    BIG5_PATTERNS.comment_type(comment_dbcs)
}

impl CommentPatterns {
    /// Callers search the rest of an article again after each comment. This stops at the next one,
    /// because a search for each type through the whole rest takes quadratic time.
    pub fn first_comment(&self, content: &[u8]) -> Option<usize> {
        let mut line_start = 0;
        while line_start < content.len() {
            let line = &content[line_start..];
            let line = &line[..index_byte(line, b'\n').unwrap_or(line.len())];
            if self.comment_type(line).0 != COMMENT_TYPE_UNKNOWN {
                return Some(line_start);
            }
            line_start += line.len() + 1;
        }
        None
    }

    pub fn comment_type<'a>(&self, line: &'a [u8]) -> (CommentType, &'a [u8]) {
        if line.starts_with(self.green_prefix) {
            if let Some(rest) = line.strip_prefix(self.edit) {
                return (COMMENT_TYPE_EDIT, rest);
            }
            if self.is_forward(line) {
                return (COMMENT_TYPE_FORWARD, &line[self.forward_prefix.len()..]);
            }
        } else if let Some(rest) = line.strip_prefix(self.recommend) {
            return (COMMENT_TYPE_RECOMMEND, rest);
        } else if let Some(rest) = line.strip_prefix(self.boo) {
            return (COMMENT_TYPE_BOO, rest);
        } else if let Some(rest) = line.strip_prefix(self.arrow) {
            return (COMMENT_TYPE_COMMENT, rest);
        } else if self.is_deleted(line) {
            return (COMMENT_TYPE_DELETED, &line[self.deleted_prefix.len()..]);
        }
        (COMMENT_TYPE_UNKNOWN, line)
    }

    /// `line` starts with the green prefix, and there must be no other space before the mark.
    fn is_forward(&self, line: &[u8]) -> bool {
        index(line, self.forward)
            .is_some_and(|idx| !line[self.green_prefix.len()..idx].contains(&b' '))
    }

    fn is_deleted(&self, line: &[u8]) -> bool {
        let after_word = |text: &'static [u8], line: &'_ [u8]| -> Option<usize> {
            let end = index_byte(line, b' ')?;
            line[end..].starts_with(text).then_some(end + text.len())
        };
        let Some(line) = line.strip_prefix(self.deleted_prefix) else {
            return false;
        };
        after_word(self.deleted_infix0, line)
            .is_some_and(|end| after_word(self.deleted_infix1, &line[end..]).is_some())
    }
}
