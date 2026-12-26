use chrono_tz::Tz;

use crate::configutil::Global;

/// The location of `TIME_LOCATION`, set by `init_config`.
pub static TIMEZONE: Global<Tz> = Global::new(|| Tz::Asia__Taipei);

pub static VERSION: Global<String> = Global::new(|| {
    option_env!("PTTBBS_BACKEND_VERSION")
        .unwrap_or_default()
        .into()
});
pub static GIT_VERSION: Global<String> = Global::new(|| {
    option_env!("PTTBBS_BACKEND_GIT_VERSION")
        .unwrap_or_default()
        .into()
});

pub const LEN_DATE_YEAR_TIME_STR: usize = "01/02/2006 15:04:05".len();
pub const LEN_DATE_MIN_STR: usize = "2006/01/02 15:04".len();

pub const COLOR_PREFIX_BYTES: &[u8] = b"\x1b[";
pub const COLOR_POSTFIX_BYTES: &[u8] = b"m";
pub const COLOR_RESET_BYTES: &[u8] = b"\x1b[m";

pub const POSTTIME_REJECT: isize = 15;

pub const TEMPLATE_EMAIL: &str = "__EMAIL__";
pub const TEMPLATE_TOKEN: &str = "__TOKEN__";
pub const TEMPLATE_USER: &str = "__USER__";
pub const TEMPLATE_URL: &str = "__URL__";
pub const TEMPLATE_BBSNAME: &str = "__BBSNAME__";
pub const TEMPLATE_BBSNAME_EN: &str = "__BBSNAME_EN__";

pub const ZK_USER_ID_KEY: &str = "PTTBBS_USER_ID";

pub const WEB_CLIENT_ID: &str = "web";
