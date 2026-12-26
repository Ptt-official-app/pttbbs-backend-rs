use crate::gocompat::Duration;

pub const TITLE_REGEX_N_GRAM: isize = 5;
pub const TIME_CALC_ALL_USER_VISIT_COUNTS: Duration = Duration::from_secs(-10 * 60);

pub const MAX_CONTENT_BLOCK: isize = 5;

pub const MAX_ALL_CONTENT_BLOCK: isize = 2000;

/// each round reads up to limit+1 articles, so a request scans at most 10 * (limit+1) articles.
pub const MAX_ARTICLE_SUMMARIES_BY_REGEX_ROUNDS: isize = 10;

pub const STR_REPLY: &str = "Re:";
pub const STR_REPLY_LOWER: &str = "re:";

pub const STR_FORWARD: &str = "Fw:";
pub const STR_FORWARD_LOWER: &str = "fw:";

pub const STR_LEGACY_FORWARD: &str = "[轉錄]";

pub const MAX_COMMENT_BYTES: isize = 90;

pub const EMAIL_VERIFICATION_TOKEN_LEN: usize = 32;

pub const RDB_PREFIX_SEPARATOR: &str = ":";
pub const RDB_PREFIX_2FA: &str = "2fa:";
pub const RDB_PREFIX_2FA_ATTEMPT: &str = "2faattempt:";
pub const RDB_PREFIX_AUTH_RATE_LIMIT: &str = "authratelimit:";
pub const RDB_PREFIX_EMAIL: &str = "email:";
pub const RDB_PREFIX_LOCK: &str = "lock:";
pub const RDB_PREFIX_OIDC_OP_CODE: &str = "opcode:";
pub const RDB_PREFIX_OIDC_OP_REQUEST: &str = "opreq:";
pub const RDB_PREFIX_OIDC_OP_REQUEST_CHALLENGE: &str = "opreqchal:";
pub const RDB_PREFIX_OIDC_OP_REQUEST_IS_AUTH: &str = "opreqauth:";
pub const RDB_PREFIX_OIDC_OP_REQUEST_CALLBACK_SECRET: &str = "opreqcbsecret:";
pub const RDB_OIDC_OP_REQUEST_TRUE: &str = "1";
pub const RDB_PREFIX_OIDC_OP_CHALLENGE: &str = "opchal:";
pub const RDB_PREFIX_OIDC_OP_ACCESS_TOKEN: &str = "opaccess:";
pub const RDB_PREFIX_OIDC_OP_ACCESS_TOKEN_SUBJECT_CLIENTID: &str = "opaccesssubcli:";
pub const RDB_PREFIX_OIDC_OP_REFRESH_TOKEN: &str = "oprefresh:";

pub const DEFAULT_POST_TYPE: [&str; 8] = [
    "問題", "建議", "討論", "心得", "閒聊", "請益", "情報", "公告",
];
