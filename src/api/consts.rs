use std::sync::Arc;

use crate::configutil::Global;
use crate::gocompat::{Duration, Map};
use crate::types::{NanoTS, TS_TO_NANO_TS};

pub const DEFAULT_MAX_ARTICLE_BLOCK_LIST: isize = 1;
pub const DEFAULT_MAX_LIST: isize = 200;
pub const DEFAULT_DESCENDING: bool = true;
pub const DEFAULT_ASCENDING: bool = true;

pub const ARTICLE_LOCK_TS: isize = 10;
pub const ARTICLE_LOCK_TS_DURATION: Duration = Duration::from_secs(ARTICLE_LOCK_TS as i64);
pub const ARTICLE_LOCK_NANO_TS: NanoTS = NanoTS(ARTICLE_LOCK_TS as i64 * TS_TO_NANO_TS.0);

pub const HTML_CACHE_CONTROL_TS: isize = 3600;
pub const JS_CACHE_CONTROL_TS: isize = 86400 * 365;

pub const OFFSET_MTIME_NANO_TS: NanoTS = TS_TO_NANO_TS;

pub const REFRESH_IS_OVER18_NANO_TS: NanoTS = NanoTS(86400 * TS_TO_NANO_TS.0);

pub const INIT_USERNAME_PREFIX: &str = "friend";
pub const INIT_USERNAME_RANDOM_LEN: usize = 6;

pub const GET_ARTICLE_CONTENT_INFO_TOO_SOON_NANO_TS: NanoTS =
    NanoTS(ARTICLE_LOCK_NANO_TS.0 + TS_TO_NANO_TS.0);

/// Replaced as a whole while requests read it. `None` until it is loaded.
pub static BRDNAME_WHITE_LIST_MAP: Global<Option<Arc<Map<String, isize>>>> = Global::new(|| None);

/// Like [`BRDNAME_WHITE_LIST_MAP`].
pub static BRDNAME_BLACK_LIST_MAP: Global<Option<Arc<Map<String, bool>>>> = Global::new(|| None);

pub const MAX_USER_FAVORITES_BUF_SIZE: usize = 65535;

pub const DEFAULT_FAV_TITLE: &str = "新的目錄";

pub const IS_OVER_18_SUBSTRING: &str = "document.cookie.indexOf('over18=1') === -1)";

/// `MIME_TYPE_MAP`, by the extension of the file with its dot.
pub fn mime_type(extension: &str) -> Option<&'static str> {
    match extension {
        ".js" => Some("text/javascript"),
        ".html" => Some("text/html"),
        ".map" => Some("application/json"),
        _ => None,
    }
}
