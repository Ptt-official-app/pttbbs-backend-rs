use crate::gocompat::Error;

pub const ERR_NO_LOCK: Error = Error::new("no lock");
pub const ERR_NO_MATCH: Error = Error::new("no match");
pub const ERR_NO_UPDATE: Error = Error::new("no update");
pub const ERR_NO_CREATE: Error = Error::new("no create");
pub const ERR_INVALID_USER_FAVORITES: Error = Error::new("invalid user favorites");
pub const ERR_RDB_ALREADY_EXISTS: Error = Error::new("rdb already exists");

pub const ERR_NOT_FOUND: Error = Error::new("not found");

pub const ERR_CLIENT_ALREADY_EXISTS: Error = Error::new("client already exists");

pub const ERR_INVALID_PTT_BID: Error = Error::new("invalid bid");
