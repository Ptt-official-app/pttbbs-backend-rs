use crate::configutil::Global;
use crate::types::{NanoTS, TS_TO_NANO_TS};

pub static LEMMY_ADMIN_TOKEN: Global<String> = Global::new(String::new);
pub static LEMMY_ADMIN_TOKEN_NS: Global<NanoTS> = Global::new(|| NanoTS(0));
pub const LEMMY_ADMIN_TOKEN_REFRESH_NS: NanoTS = NanoTS(3600 * TS_TO_NANO_TS.0);
