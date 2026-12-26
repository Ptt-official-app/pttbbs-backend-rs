use super::match_comment::CommentPatterns;
use crate::pttbbs::ptttype::CommentType;

/// `\x1b[1;37m推 \x1b[33mabcd\x1b[m\x1b[33m: 讚          \x1b[m 1.2.3.4 01/28 12:34`
pub const MATCH_COMMENT_RECOMMEND_STR: &str = "\x1b[1;37m推 \x1b[33m";

pub const MATCH_COMMENT_BOO_STR: &str = "\x1b[1;31m噓 \x1b[33m";

/// `\x1b[1;31m→ \x1b[33mSYSOP\x1b[m\x1b[33m:推推        \x1b[m 12/13 03:51`
pub const MATCH_COMMENT_ARROW_STR: &str = "\x1b[1;31m→ \x1b[33m";

pub const MATCH_DEFAULT_INFIX_STR: &str = "\x1b[m\x1b[33m";

/// `※ 編輯: abcd      來自: 1.2.3.4        (10/03 14:42)`
pub const MATCH_COMMENT_EDIT_STR: &str = "※ 編輯: ";

pub const MATCH_COMMENT_EDIT_FROM_STR: &str = "來自: ";

/// `※ \x1b[1;32mabcd\x1b[0;32m:轉錄至看板 OriginalSong\x1b[m        01/26 17:19`
/// or, to a hidden board, `※ abcd:轉錄至某隱形看板`
pub const MATCH_COMMENT_FORWARD_STR: &str = "\x1b[0;32m:轉錄至";
pub const MATCH_COMMENT_FORWARD_BOARD_STR: &str = "看板 ";
pub const MATCH_COMMENT_FORWARD_PREFIX_STR: &str = "※ \x1b[1;32m";

/// `\x1b[1;30m(abcd 刪除 abcd 的推文: 誤植)\x1b[m`
pub const MATCH_COMMENT_DELETED_PREFIX_STR: &str = "\x1b[1;30m(";
pub const MATCH_COMMENT_DELETED_INFIX0_STR: &str = " 刪除 ";
pub const MATCH_COMMENT_DELETED_INFIX1_STR: &str = " 的推文: ";
pub const MATCH_COMMENT_DELETED_POSTFIX_STR: &str = ")\x1b[m";

pub const MATCH_COMMENT_GREEN_PREFIX_STR: &str = "※ ";

const UTF8_PATTERNS: CommentPatterns = CommentPatterns {
    recommend: MATCH_COMMENT_RECOMMEND_STR.as_bytes(),
    boo: MATCH_COMMENT_BOO_STR.as_bytes(),
    arrow: MATCH_COMMENT_ARROW_STR.as_bytes(),
    edit: MATCH_COMMENT_EDIT_STR.as_bytes(),
    forward: MATCH_COMMENT_FORWARD_STR.as_bytes(),
    forward_prefix: MATCH_COMMENT_FORWARD_PREFIX_STR.as_bytes(),
    deleted_prefix: MATCH_COMMENT_DELETED_PREFIX_STR.as_bytes(),
    deleted_infix0: MATCH_COMMENT_DELETED_INFIX0_STR.as_bytes(),
    deleted_infix1: MATCH_COMMENT_DELETED_INFIX1_STR.as_bytes(),
    green_prefix: MATCH_COMMENT_GREEN_PREFIX_STR.as_bytes(),
};

/// [`match_comment`](super::match_comment) for UTF-8.
pub fn match_comment_str(content: &[u8]) -> Option<usize> {
    UTF8_PATTERNS.first_comment(content)
}

/// [`match_comment_type`](super::match_comment_type) for UTF-8.
pub fn match_comment_type_str(comment_dbcs: &[u8]) -> (CommentType, &[u8]) {
    UTF8_PATTERNS.comment_type(comment_dbcs)
}
