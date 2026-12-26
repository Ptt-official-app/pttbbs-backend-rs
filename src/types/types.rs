use chrono::{NaiveDate, NaiveDateTime, TimeDelta};

use super::consts::TIMEZONE;
use crate::configutil::{ConfigValue, Viper};
use crate::gocompat::Time;
use crate::gocompat::base64::Encoding;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::gostring::decode_utf8;
use crate::gocompat::strconv::atoi;
use crate::gocompat::time::parse;
use crate::pttbbs::bbs::{ArticleID, BBoardID, ERR_INVALID_BBOARD_ID};
use crate::pttbbs::types::Time4;
use crate::{go_newtype, go_string_type};

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ReadStatus(pub u8) with ReadStatus::string;

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ManArticleID(pub String);

    /// Always queried and updated together with an ArticleID or a ManArticleID.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ContentID(pub String);

    /// The create time and an md5 that covers the owner. The md5 alone would be the same for
    /// equal comments of an owner within a minute.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct CommentID(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct BoardArticleID(pub String);

    /// Unix time in nanoseconds.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct NanoTS(pub i64);

    /// Unix time in seconds.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Time8(pub i64);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Time8861(pub String);
}

go_string_type!(ManArticleID, ContentID, CommentID, BoardArticleID, Time8861);

pub const READ_STATUS_UNREAD: ReadStatus = ReadStatus(0);
pub const READ_STATUS_CREATE_TIME: ReadStatus = ReadStatus(1);
pub const READ_STATUS_COMMENT_TIME: ReadStatus = ReadStatus(2);
pub const READ_STATUS_MTIME: ReadStatus = ReadStatus(3);

impl ReadStatus {
    pub fn string(&self) -> String {
        match *self {
            READ_STATUS_CREATE_TIME => "read-create",
            READ_STATUS_MTIME => "read-mtime",
            READ_STATUS_COMMENT_TIME => "read-comment",
            _ => "unread",
        }
        .to_string()
    }
}

impl ManArticleID {
    /// 0 for a directory of the man pages. Panics on an empty id, as Go does.
    pub fn to_create_time(&self) -> NanoTS {
        let id = self.0.as_bytes();
        if id[0] == b'D' {
            return NanoTS(0);
        }
        let basename = id.rsplit(|c| *c == b'/').next().unwrap_or_default();
        let Some(create_time) = basename.get(2..12) else {
            tracing::warn!("ManArticleID.ToCreateTime: invalid basename: m: {self}");
            return NanoTS(0);
        };
        match atoi(&decode_utf8(create_time)) {
            Ok(create_time) => Time8(create_time as i64).to_nano_ts(),
            Err(_) => NanoTS(0),
        }
    }
}

pub fn to_content_id(nano_ts: NanoTS, md5: &str) -> ContentID {
    ContentID(format!("{}:{md5}", nano_ts.base64()))
}

pub fn to_comment_id(nano_ts: NanoTS, md5: &str) -> CommentID {
    CommentID(format!("{}:{md5}", nano_ts.base64()))
}

pub fn to_reply_id(comment_id: &CommentID) -> CommentID {
    CommentID(format!("{comment_id}:R"))
}

pub fn is_reply_id(comment_id: &CommentID) -> bool {
    comment_id.0.ends_with(":R")
}

pub const TS_TO_NANO_TS: NanoTS = NanoTS(1_000_000_000);
pub const MIN_TO_NANO_TS: NanoTS = NanoTS(60 * TS_TO_NANO_TS.0);
pub const YEAR_NANO_TS: NanoTS = NanoTS(365 * 86400 * TS_TO_NANO_TS.0);

pub fn to_board_article_id(board_id: &BBoardID, article_id: &ArticleID) -> BoardArticleID {
    BoardArticleID(format!("{board_id}:{article_id}"))
}

impl BoardArticleID {
    pub fn deserialize(&self) -> Result<(BBoardID, ArticleID)> {
        let parts: Vec<&str> = self.0.split(':').collect();
        let [board_id, article_id] = parts[..] else {
            return Err(ERR_INVALID_BBOARD_ID);
        };
        Ok((board_id.into(), article_id.into()))
    }
}

pub fn time4_to_nano_ts(t: Time4) -> NanoTS {
    Time8(i64::from(t.0)).to_nano_ts()
}

impl Time8 {
    /// Wraps around on overflow, like Go.
    pub fn to_nano_ts(self) -> NanoTS {
        NanoTS(self.0.wrapping_mul(TS_TO_NANO_TS.0))
    }
}

pub fn now_ts() -> Time8 {
    now_nano_ts().to_time8()
}

impl NanoTS {
    pub fn to_time8(self) -> Time8 {
        Time8(self.0 / TS_TO_NANO_TS.0)
    }

    pub fn to_time4(self) -> Time4 {
        Time4((self.0 / TS_TO_NANO_TS.0) as i32)
    }

    pub fn to_time(self) -> Time {
        Time::from_unix(self.0 / TS_TO_NANO_TS.0, self.0 % TS_TO_NANO_TS.0)
            .in_location(TIMEZONE.get())
    }

    /// The start of the minute, which is the time slot of a comment.
    pub fn to_nano_ts_by_min(self) -> NanoTS {
        NanoTS(self.0 / MIN_TO_NANO_TS.0 * MIN_TO_NANO_TS.0)
    }

    pub fn base64(self) -> String {
        Encoding::RawUrl.encode(&self.0.to_be_bytes())
    }
}

/// Go's integer arithmetic on the type, which wraps around on overflow.
macro_rules! arithmetic {
    ($($trait:ident $method:ident $wrapping:ident;)*) => {$(
        impl std::ops::$trait for NanoTS {
            type Output = NanoTS;

            fn $method(self, other: NanoTS) -> NanoTS {
                NanoTS(self.0.$wrapping(other.0))
            }
        }
    )*};
}

arithmetic! {
    Add add wrapping_add;
    Sub sub wrapping_sub;
}

impl ConfigValue for NanoTS {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_int64(prefix, idx).map(NanoTS)
    }
}

/// Panics when the text is shorter than eight decoded bytes, as Go does.
pub fn base64_to_nano_ts(b64: &str) -> Result<NanoTS> {
    let data = Encoding::RawUrl
        .decode(b64.as_bytes())
        .map_err(Error::from_display)?;
    let mut nano_ts = [0; 8];
    nano_ts.copy_from_slice(&data[..8]);
    Ok(NanoTS(i64::from_be_bytes(nano_ts)))
}

pub fn now_nano_ts() -> NanoTS {
    time_to_nano_ts(Time::now())
}

pub fn time_to_nano_ts(t: Time) -> NanoTS {
    NanoTS(t.unix_nano())
}

/// `2006/01/02`, used in old comments.
pub fn date_str_to_time(date_str: &str) -> Result<Time> {
    parse_in_timezone("2006/01/02", date_str)
}

/// `01/02/2006 15:04:05`, used in the edit records of an article.
pub fn date_year_time_str_to_time(date_year_time_str: &str) -> Result<Time> {
    parse_in_timezone("01/02/2006 15:04:05", date_year_time_str)
}

/// `2006/01/02 15:04`, used in comments.
pub fn date_min_str_to_time(date_time_str: &str) -> Result<Time> {
    parse_in_timezone("2006/01/02 15:04", date_time_str)
}

fn parse_in_timezone(layout: &str, value: &str) -> Result<Time> {
    parse(layout, value, TIMEZONE.get()).map_err(Error::from_display)
}

/// `time.Date`: values outside their range carry over, so month 13 is January of the next year.
pub fn new_date_time(
    year: isize,
    month: isize,
    day: isize,
    hr: isize,
    minute: isize,
    second: isize,
) -> Time {
    let months = year * 12 + month - 1;
    let first_of_month = NaiveDate::from_ymd_opt(
        months.div_euclid(12) as i32,
        months.rem_euclid(12) as u32 + 1,
        1,
    )
    .unwrap_or_default();
    let seconds = (((day - 1) * 24 + hr) * 60 + minute) * 60 + second;
    let local = NaiveDateTime::from(first_of_month) + TimeDelta::seconds(seconds as i64);
    Time::from_local(local, TIMEZONE.get())
}
