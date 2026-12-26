use crate::gocompat::Error;

pub const ERR_INVALID_CLIENT: Error = Error::new("invalid client");
pub const ERR_INVALID_TOKEN: Error = Error::new("invalid token");

pub const ERR_INVALID_SIGNING_KEY: Error = Error::new("invalid signing key");
