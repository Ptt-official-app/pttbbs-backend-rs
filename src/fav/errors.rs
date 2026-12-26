use crate::gocompat::Error;

pub const ERR_INVALID_FAV_BOARD: Error = Error::new("invalid fav-board");
pub const ERR_INVALID_FAV_LINE: Error = Error::new("invalid fav-line");
pub const ERR_INVALID_FAV_FOLDER: Error = Error::new("invalid fav-folder");
pub const ERR_INVALID_FAV_TYPE: Error = Error::new("invalid fav-type");
pub const ERR_INVALID_FAV_RECORD: Error = Error::new("invalid fav-record");
pub const ERR_INVALID_FAV4_RECORD: Error = Error::new("invalid fav4-record");
pub const ERR_OUTDATED_FAV: Error = Error::new("outdated fav");
pub const ERR_TOO_MANY_FAVS: Error = Error::new("too many favs");
pub const ERR_TOO_MANY_LINES: Error = Error::new("too many lines");
pub const ERR_TOO_MANY_FOLDERS: Error = Error::new("too many folders");
pub const ERR_TOO_MUCH_DEPTH: Error = Error::new("too much depth");

pub const ERR_INVALID_LEVEL_IDX: Error = Error::new("invalid level-idx");
