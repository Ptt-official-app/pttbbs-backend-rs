//! Go's `time.Time` and `time.Duration`.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Add;

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;

use super::GoValue;
use super::bson::{self, DecodeError, RawValue};
use super::error::{self, Error};
use super::json::decode::{DecodeResult, Decoder, Fail, JsonError};
use crate::go_newtype;

pub const RFC3339: &str = "2006-01-02T15:04:05Z07:00";

/// `0001-01-01T00:00:00Z`.
const ZERO_TIME_UNIX: i64 = -62_135_596_800;

/// The Gregorian calendar repeats after this many seconds.
const SECONDS_IN_400_YEARS: i64 = 146_097 * 86_400;

/// An instant and the offset it is shown in. `Default` is Go's zero time, year 1 in UTC.
///
/// Not a `chrono::DateTime`, whose years and offsets have a smaller range than in Go: a stored
/// date outside of it must not turn into another one.
#[derive(Clone, Copy)]
pub struct Time {
    unix: i64,
    nanos: u32,
    /// Seconds east of UTC.
    offset: i32,
}

/// Like `t.Equal(u)`, which ignores the offsets.
impl PartialEq for Time {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Time {}

impl Ord for Time {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.unix, self.nanos).cmp(&(other.unix, other.nanos))
    }
}

impl PartialOrd for Time {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for Time {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.unix, self.nanos).hash(state);
    }
}

/// `t.Add(d)`.
impl Add<Duration> for Time {
    type Output = Time;

    fn add(self, duration: Duration) -> Time {
        let second = Duration::SECOND.0;
        let nanos = i64::from(self.nanos) + duration.0 % second;
        Time {
            offset: self.offset,
            ..Time::from_unix(self.unix.wrapping_add(duration.0 / second), nanos)
        }
    }
}

/// The offset of a location at an instant. Outside the range of chrono the first or the last
/// offset of the location applies.
fn offset_at(location: Tz, unix: i64) -> i32 {
    let limit = if unix < 0 {
        DateTime::<Utc>::MIN_UTC
    } else {
        DateTime::<Utc>::MAX_UTC
    };
    let utc = DateTime::from_timestamp(unix, 0).unwrap_or(limit);
    location
        .offset_from_utc_datetime(&utc.naive_utc())
        .fix()
        .local_minus_utc()
}

impl Time {
    pub fn now() -> Self {
        Utc::now().into()
    }

    /// `time.Unix(sec, nsec)`, in UTC.
    pub fn from_unix(seconds: i64, nanoseconds: i64) -> Self {
        Time {
            unix: seconds.wrapping_add(nanoseconds.div_euclid(1_000_000_000)),
            nanos: nanoseconds.rem_euclid(1_000_000_000) as u32,
            offset: 0,
        }
    }

    /// `time.Date(..., location)` for a wall clock time.
    pub fn from_local(local: NaiveDateTime, location: Tz) -> Self {
        // time.Date guesses the offset from the wall clock read as UTC, then corrects it once.
        // This also decides which side of a daylight saving change is used.
        let wall_clock = local.and_utc();
        let guess = offset_at(location, wall_clock.timestamp());
        let offset = offset_at(location, wall_clock.timestamp() - i64::from(guess));
        Time::with_offset(wall_clock, offset).in_location(location)
    }

    fn with_offset(wall_clock: DateTime<Utc>, offset: i32) -> Self {
        Time {
            unix: wall_clock.timestamp() - i64::from(offset),
            nanos: wall_clock.timestamp_subsec_nanos(),
            offset,
        }
    }

    /// `t.In(location)`.
    pub fn in_location(self, location: Tz) -> Self {
        Time {
            offset: offset_at(location, self.unix),
            ..self
        }
    }

    /// `t.Year()`.
    pub fn year(self) -> i64 {
        self.wall_clock().0
    }

    pub fn unix(self) -> i64 {
        self.unix
    }

    /// `t.UnixNano()`, which wraps around outside the years 1678 to 2262.
    pub fn unix_nano(self) -> i64 {
        self.unix
            .wrapping_mul(1_000_000_000)
            .wrapping_add(i64::from(self.nanos))
    }

    /// `t.Format(time.RFC3339Nano)`.
    pub fn format_rfc3339_nano(self) -> String {
        let fraction = if self.nanos == 0 {
            String::new()
        } else {
            format!(".{:09}", self.nanos)
                .trim_end_matches('0')
                .to_string()
        };
        self.format_with_fraction(&fraction)
    }

    /// `t.Format("01/02/2006 15:04:05")`, for the years 0 to 9999.
    pub fn format_date_time(self) -> String {
        let (year, date_time) = self.wall_clock();
        date_time
            .format(&format!("%m/%d/{year:04} %H:%M:%S"))
            .to_string()
    }

    /// `t.Format(time.RFC3339)`.
    pub fn format_rfc3339(self) -> String {
        self.format_with_fraction("")
    }

    fn format_with_fraction(self, fraction: &str) -> String {
        let (year, date_time) = self.wall_clock();
        let sign = if year < 0 { "-" } else { "" };
        format!(
            "{sign}{:04}-{}{fraction}{}",
            year.abs(),
            date_time.format("%m-%dT%H:%M:%S"),
            self.zone()
        )
    }

    /// The year, and a time of a year with the same calendar that chrono can hold.
    fn wall_clock(self) -> (i64, DateTime<Utc>) {
        let local = self.unix.saturating_add(i64::from(self.offset));
        let date_time = DateTime::from_timestamp(local.rem_euclid(SECONDS_IN_400_YEARS), 0)
            .expect("the time is in the 400 years from 1970");
        let year = i64::from(date_time.year()) + 400 * local.div_euclid(SECONDS_IN_400_YEARS);
        (year, date_time)
    }

    fn zone(self) -> String {
        if self.offset == 0 {
            return "Z".to_string();
        }
        let minutes = self.offset / 60;
        let sign = if minutes < 0 { '-' } else { '+' };
        let minutes = minutes.abs();
        format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

impl Default for Time {
    fn default() -> Self {
        Time::from_unix(ZERO_TIME_UNIX, 0)
    }
}

impl From<DateTime<Utc>> for Time {
    fn from(value: DateTime<Utc>) -> Self {
        Time::with_offset(value, 0)
    }
}

impl fmt::Debug for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_rfc3339_nano())
    }
}

impl GoValue for Time {
    fn go_type(&self) -> String {
        "time.Time".to_string()
    }

    fn is_zero(&self) -> bool {
        *self == Time::default()
    }

    fn is_empty(&self) -> bool {
        false
    }

    fn reports_zero(&self) -> bool {
        self.is_zero()
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        let out_of_range = if !(0..=9999).contains(&self.wall_clock().0) {
            Some("year outside of range [0,9999]")
        } else if self.offset.abs() >= 24 * 3600 {
            Some("timezone hour outside of range [0,23]")
        } else {
            None
        };
        if let Some(reason) = out_of_range {
            return Err(Error::from_display(format!(
                "json: error calling MarshalJSON for type time.Time: Time.MarshalJSON: {reason}"
            )));
        }
        out.push(b'"');
        out.extend_from_slice(self.format_rfc3339_nano().as_bytes());
        out.push(b'"');
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        if decoder.take_null() {
            return Ok(());
        }
        let fail = |message: String| Fail::Error(JsonError::Other(message));
        if decoder.peek() != b'"' {
            return Err(fail(
                "Time.UnmarshalJSON: input is not a JSON string".to_string(),
            ));
        }
        // Go does not unescape the string.
        let raw = decoder.raw_value();
        let text = super::gostring::decode_utf8(&raw[1..raw.len() - 1]);
        *self = parse(RFC3339, &text, Tz::UTC).map_err(|e| fail(e.to_string()))?;
        Ok(())
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        let millis = self
            .unix
            .wrapping_mul(1000)
            .wrapping_add(i64::from(self.nanos / 1_000_000));
        out.extend_from_slice(&millis.to_le_bytes());
        Ok(bson::DATE_TIME)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        let from_millis = |millis: i64| {
            Time::from_unix(millis.div_euclid(1000), millis.rem_euclid(1000) * 1_000_000)
        };
        *self = match value.element_type {
            bson::DATE_TIME | bson::INT64 => from_millis(value.as_i64()),
            // The seconds are the upper half of a timestamp.
            bson::TIMESTAMP => Time::from_unix(i64::from((value.as_i64() >> 32) as u32), 0),
            bson::STRING => {
                let text = super::gostring::decode_utf8(&bson::decode_string(value)?);
                parse(BSON_LAYOUT, &text, Tz::UTC)
                    .map(|time| time.in_location(Tz::UTC))
                    .map_err(|e| DecodeError::new(e.to_string()))?
            }
            bson::NULL | bson::UNDEFINED => Time::default(),
            other => {
                return Err(DecodeError::new(format!(
                    "cannot decode {} into a time.Time",
                    bson::type_name(other)
                )));
            }
        };
        Ok(())
    }

    fn form_set(&mut self, value: &str) -> Result<(), String> {
        let value = value.trim();
        *self = if value.is_empty() {
            Time::default()
        } else {
            parse(RFC3339, value, Tz::UTC).map_err(|e| e.to_string())?
        };
        Ok(())
    }

    fn go_string(&self) -> String {
        self.format_rfc3339()
    }
}

go_newtype! {
    /// A Go `time.Duration`: nanoseconds.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Duration(pub i64);
}

impl Duration {
    pub const SECOND: Duration = Duration(1_000_000_000);

    /// `time.Duration(seconds) * time.Second`, which wraps around on overflow like in Go.
    pub const fn from_secs(seconds: i64) -> Self {
        Duration(seconds.wrapping_mul(Self::SECOND.0))
    }

    /// `Duration.Seconds`. Go converts the two parts separately, which can round differently from
    /// one division.
    pub fn seconds(self) -> f64 {
        let nanoseconds = self.0 % Self::SECOND.0;
        (self.0 / Self::SECOND.0) as f64 + nanoseconds as f64 / 1e9
    }

    /// The standard library duration. A negative one becomes zero, which is how Go's timers and
    /// contexts treat it.
    pub fn to_std(self) -> std::time::Duration {
        std::time::Duration::from_nanos(self.0.max(0) as u64)
    }
}

/// `Duration.String`, such as `1h2m3.5s` or `1.5ms`.
impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const SECOND: u64 = Duration::SECOND.0 as u64;
        let nanoseconds = self.0.unsigned_abs();
        let text = match nanoseconds {
            0 => "0s".to_string(),
            1..1_000 => format!("{nanoseconds}ns"),
            1_000..1_000_000 => format!("{}µs", decimal(nanoseconds, 1_000)),
            1_000_000..SECOND => format!("{}ms", decimal(nanoseconds, 1_000_000)),
            _ => {
                let minutes = nanoseconds / SECOND / 60;
                let seconds = decimal(nanoseconds - minutes * 60 * SECOND, SECOND);
                match (minutes / 60, minutes % 60) {
                    (0, 0) => format!("{seconds}s"),
                    (0, minutes) => format!("{minutes}m{seconds}s"),
                    (hours, minutes) => format!("{hours}h{minutes}m{seconds}s"),
                }
            }
        };
        let sign = if self.0 < 0 { "-" } else { "" };
        f.pad(&format!("{sign}{text}"))
    }
}

/// `value / unit` without zeros at the end. The unit is a power of ten.
fn decimal(value: u64, unit: u64) -> String {
    let digits = unit.ilog10() as usize;
    let text = format!("{}.{:0digits$}", value / unit, value % unit);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `time.ParseError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}

/// The `time` package has its own quoting, which escapes everything outside printable ASCII.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for b in text.bytes() {
        match b {
            b'"' | b'\\' => out.extend(['\\', b as char]),
            b' '..=0x7f => out.push(b as char),
            b => out.push_str(&format!("\\x{b:02x}")),
        }
    }
    out.push('"');
    out
}

/// `time.LoadLocation` for a zone name.
pub fn load_location(name: &str) -> error::Result<Tz> {
    if name.is_empty() {
        return Ok(Tz::UTC);
    }
    name.parse()
        .map_err(|_| Error::from_display(format!("unknown time zone {name}")))
}

/// The layout the driver uses for a time stored as a string.
const BSON_LAYOUT: &str = "2006-01-02T15:04:05.999Z07:00";

const ELEMENTS: [&str; 8] = ["2006", "Z07:00", "01", "02", "15", "04", "05", ".999"];

/// Splits a layout into the literal text, the next element and the rest.
fn next_element(layout: &str) -> (&str, &'static str, &str) {
    for i in 0..layout.len() {
        if let Some(element) = ELEMENTS.iter().find(|e| layout[i..].starts_with(**e)) {
            return (&layout[..i], element, &layout[i + element.len()..]);
        }
    }
    (layout, "", "")
}

/// `time.ParseInLocation` for layouts made of the elements the backend uses.
pub fn parse(layout: &str, value: &str, location: Tz) -> Result<Time, ParseError> {
    let cannot_parse = |rest: &str, element: &str| {
        ParseError(format!(
            "parsing time {} as {}: cannot parse {} as {}",
            quote(value),
            quote(layout),
            quote(rest),
            quote(element)
        ))
    };
    let failed = |message: &str| ParseError(format!("parsing time {}: {message}", quote(value)));

    let (mut year, mut month, mut day) = (0, 1, 1);
    let (mut hour, mut minute, mut second, mut nanos) = (0, 0, 0, 0);
    let mut offset = None;
    let mut rest_layout = layout;
    let mut rest = value;

    loop {
        let (literal, element, suffix) = next_element(rest_layout);
        rest = skip_literal(rest, literal).map_err(|at| cannot_parse(at, literal))?;
        if element.is_empty() {
            if !rest.is_empty() {
                return Err(failed(&format!("extra text: {}", quote(rest))));
            }
            break;
        }
        rest_layout = suffix;
        let start = rest;
        let bad = || cannot_parse(start, element);
        let mut number = |digits: usize| -> Result<u32, ParseError> {
            let (number, after) = take_number(rest, digits).ok_or_else(bad)?;
            rest = after;
            Ok(number)
        };
        match element {
            "2006" => year = number(4)?,
            "01" => {
                month = number(2)?;
                if !(1..=12).contains(&month) {
                    return Err(failed("month out of range"));
                }
            }
            "02" => day = number(2)?,
            "15" => {
                // Go accepts a one-digit hour here.
                hour = number(2).or_else(|_| number(1))?;
                if hour > 23 {
                    return Err(failed("hour out of range"));
                }
            }
            "04" => {
                minute = number(2)?;
                if minute > 59 {
                    return Err(failed("minute out of range"));
                }
            }
            "05" => {
                second = number(2)?;
                if second > 59 {
                    return Err(failed("second out of range"));
                }
                (nanos, rest) = take_fraction(rest);
            }
            // The fraction is optional, and the seconds have already taken it.
            ".999" => {}
            _ => {
                let (seconds, after) = take_zone(rest).ok_or_else(bad)?;
                if let Err(part) = seconds {
                    return Err(failed(&format!("time zone offset {part} out of range")));
                }
                offset = seconds.ok();
                rest = after;
            }
        }
    }

    let local = NaiveDate::from_ymd_opt(year as i32, month, day)
        .and_then(|date| date.and_hms_nano_opt(hour, minute, second, nanos))
        .ok_or_else(|| failed("day out of range"))?;
    Ok(match offset {
        None => Time::from_local(local, location),
        Some(offset) => Time::with_offset(local.and_utc(), offset),
    })
}

/// Go treats any run of spaces in the layout and the value as equal.
fn skip_literal<'a>(mut value: &'a str, mut literal: &str) -> Result<&'a str, &'a str> {
    while let Some(expected) = literal.chars().next() {
        if expected == ' ' {
            if !value.is_empty() && !value.starts_with(' ') {
                return Err(value);
            }
            literal = literal.trim_start_matches(' ');
            value = value.trim_start_matches(' ');
            continue;
        }
        value = value.strip_prefix(expected).ok_or(value)?;
        literal = &literal[expected.len_utf8()..];
    }
    Ok(value)
}

fn take_number(value: &str, digits: usize) -> Option<(u32, &str)> {
    let number = value.get(..digits)?;
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((number.parse().ok()?, &value[digits..]))
}

/// A fraction after the seconds is accepted even though the layout has none.
fn take_fraction(value: &str) -> (u32, &str) {
    let Some(digits) = value.strip_prefix(['.', ',']) else {
        return (0, value);
    };
    let length = digits
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(digits.len());
    if length == 0 {
        return (0, value);
    }
    let nanos = format!("{:0<9}", &digits[..length.min(9)]);
    (nanos.parse().unwrap_or_default(), &digits[length..])
}

type ZoneOffset = Result<i32, &'static str>;

/// Parses `Z` or `+07:00`. The inner error names the part that is out of range.
fn take_zone(value: &str) -> Option<(ZoneOffset, &str)> {
    if let Some(rest) = value.strip_prefix('Z') {
        return Some((Ok(0), rest));
    }
    let zone = value.get(..6)?;
    let rest = &value[6..];
    let sign = match zone.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let (hours, minutes) = zone[1..].split_once(':')?;
    let (hours, _) = take_number(hours, 2)?;
    let (minutes, _) = take_number(minutes, 2)?;
    let offset = if minutes > 60 {
        Err("minute")
    } else if hours > 24 {
        Err("hour")
    } else {
        Ok(sign * ((hours * 60 + minutes) * 60) as i32)
    };
    Some((offset, rest))
}
