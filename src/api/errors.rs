use crate::gocompat::Error;
use crate::types::NanoTS;

pub const ERR_INVALID_REMOTE_ADDR: Error = Error::new("invalid remote addr");

pub const ERR_INVALID_PARAMS: Error = Error::new("invalid params");
pub const ERR_INVALID_LIMIT: Error = Error::new("invalid limit");

pub const ERR_TOO_MANY_KEYWORDS: Error = Error::new("too many keywords");

pub const ERR_NO_USER_ID: Error = Error::new("no userid");
pub const ERR_NO_USERNAME: Error = Error::new("no username");
pub const ERR_LOGIN_FAILED: Error = Error::new("login failed");
pub const ERR_NOT_IMPLEMENTED: Error = Error::new("not implemented");
pub const ERR_INVALID_PATH: Error = Error::new("invalid path");
pub const ERR_INVALID_TOKEN: Error = Error::new("invalid token");
pub const ERR_INVALID_CSRF_TOKEN: Error = Error::new("invalid csrf token");
pub const ERR_TOO_MANY_ATTEMPTS: Error = Error::new("too many attempts");
pub const ERR_INVALID_ORIGIN: Error = Error::new("invalid origin");
pub const ERR_INVALID_BACKEND_STATUS_CODE: Error = Error::new("invalid backend status code");
pub const ERR_NO_USER: Error = Error::new("no user");
pub const ERR_NO_BOARD: Error = Error::new("no board");
pub const ERR_NO_ARTICLE: Error = Error::new("no article");
pub const ERR_NO_USER_BOARD: Error = Error::new("no user board");
pub const ERR_INVALID_BOARDNAME: Error = Error::new("invalid boardname");
pub const ERR_NO_EMAIL: Error = Error::new("no email");
pub const ERR_INVALID_REDIRECT: Error = Error::new("invalid redirect");

pub const ERR_ALREADY_DELETED: Error = Error::new("already deleted");
pub const ERR_FILE_NOT_FOUND: Error = Error::new("file not found");

pub const ERR_INVALID_USER: Error = Error::new("invalid user");
pub const ERR_INVALID_CLIENT: Error = Error::new("invalid client");

pub const ERR_ALREADY_EXISTS: Error = Error::new("already exists");

pub const ERR_INVALID_FAV: Error = Error::new("invalid fav");

pub const ERR_NOT_FRIEND: Error = Error::new("not friend");
pub const ERR_BOARD_BLOCKED: Error = Error::new("board blocked");
pub const ERR_BOARD_REPORTED: Error = Error::new("board reported");
pub const ERR_BOARD_BUCKET: Error = Error::new("board bucket");

pub const ERR_BOARD_NOT_POPULAR: Error = Error::new("board not popular");

pub const ERR_PERM_BOARD_CREATE_PERMISSION: Error = Error::new("no board create permission");

pub const ERR_PERM_BOARD_READ_HIDDEN: Error = Error::new("hidden board");
pub const ERR_PERM_BOARD_READ_BLOCKED: Error = Error::new("blocked board");
pub const ERR_PERM_BOARD_READ_REPORTED: Error = Error::new("reported board");

pub const ERR_PERM_BOARD_READ_NOT_OVER18: Error = Error::new("not over18");
pub const ERR_PERM_BOARD_READ_PERMISSION: Error = Error::new("no board read permission");

pub const ERR_PERM_POST_READ_ONLY: Error = Error::new("read only");
pub const ERR_PERM_POST_BANNED_BY_BOARD: Error = Error::new("banned by board");
pub const ERR_PERM_BOARD_POST_POST: Error = Error::new("no user post permission");
pub const ERR_PERM_BOARD_POST_RESTRICTED: Error = Error::new("only board friends");
pub const ERR_PERM_BOARD_POST_VIOLATE_LAW: Error = Error::new("violate law");
pub const ERR_PERM_BOARD_POST_PERMISSION: Error = Error::new("no board post permission");

pub const ERR_PERM_BOARD_POST_LOGIN_DAYS: Error = Error::new("invalid login days");
pub const ERR_PERM_BOARD_POST_POST_LIMIT: Error = Error::new("reached post limit");

pub const ERR_PERM_BOARD_EDIT_PERMISSION: Error = Error::new("no board edit permission");

pub const ERR_INVALID_STATUS_CODE: Error = Error::new("invalid status code");

pub fn err_board_cooldown(diff_nano_ts: NanoTS) -> Error {
    error_with_minutes("board cooldown", diff_nano_ts)
}

pub fn err_board_posttime(diff_nano_ts: NanoTS) -> Error {
    error_with_minutes("board posttime", diff_nano_ts)
}

pub fn err_flood_reject(diff_nano_ts: NanoTS) -> Error {
    error_with_minutes("flood reject", diff_nano_ts)
}

fn error_with_minutes(reason: &str, diff_nano_ts: NanoTS) -> Error {
    let diff_ts = diff_nano_ts.to_time8().0;
    Error::from_display(format!("{reason} {}:{:02}", diff_ts / 60, diff_ts % 60))
}
