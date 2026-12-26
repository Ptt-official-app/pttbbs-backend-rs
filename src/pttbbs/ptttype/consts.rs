use crate::gocompat::Error;

// go-pttbbs chooses these by build tag. They are the values of `-tags docker`, which the image of
// the backend is built with; without a tag Go accepts boards up to 100 only.
pub const MAX_USERS: i32 = 2000;
pub const MAX_ACTIVE: i32 = 512;
pub const MAX_BOARD: i32 = 20000;
pub const HOTBOARDCACHE: i32 = 128;

pub const IDLEN: usize = 12;
pub const BTLEN: usize = 48;
pub const FNLEN: usize = 28;

pub const PASSWD_VERSION: u32 = 4194;
pub const DEFAULT_BOARD: &str = "SYSOP";
pub const BN_SECURITY_S: &str = "Security";
pub const BN_ALLPOST_S: &str = "ALLPOST";
pub const BN_ALLHIDPOST_S: &str = "ALLHIDPOST";

pub const ERR_INVALID_BID: Error = Error::new("invalid bid");
