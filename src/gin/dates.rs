//! The dates in HTTP headers.

use std::sync::LazyLock;

use chrono::{DateTime, NaiveDate};
use regex::{Captures, Regex};

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// The three formats of `http.ParseTime`: `Fri, 02 Jan 2026 03:04:05 GMT`,
/// `Friday, 02-Jan-26 03:04:05 GMT` and `Fri Jan  2 03:04:05 2026`. The day of the week does not
/// have to be the right one.
static FORMATS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    const DAY: &str = "(?i:mon|tue|wed|thu|fri|sat|sun)";
    const LONG_DAY: &str = "(?i:monday|tuesday|wednesday|thursday|friday|saturday|sunday)";
    const MONTH: &str = "(?<month>(?i:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec))";
    const TIME: &str =
        r"(?<hour>[0-9]{1,2}):(?<minute>[0-9]{2}):(?<second>[0-9]{2})(?:[.,][0-9]+)?";
    [
        format!("^{DAY}, +(?<day>[0-9]{{2}}) +{MONTH} +(?<year>[0-9]{{4}}) +{TIME} +GMT$"),
        format!(
            "^{LONG_DAY}, +(?<day>[0-9]{{2}})-{MONTH}-(?<year>[0-9]{{2}}) +{TIME} +(?:GMT|UTC)$"
        ),
        format!("^{DAY} +{MONTH} +(?<day>[0-9]{{1,2}}) +{TIME} +(?<year>[0-9]{{4}})$"),
    ]
    .map(|format| Regex::new(&format).expect("the formats are constants"))
});

/// `http.ParseTime`, in seconds since 1970.
pub fn parse(text: &str) -> Option<i64> {
    FORMATS
        .iter()
        .find_map(|format| seconds(&format.captures(text)?))
}

fn seconds(date: &Captures) -> Option<i64> {
    let number = |name: &str| date[name].parse::<u32>().ok();
    let year = match (date["year"].len(), number("year")? as i32) {
        (2, year @ 69..) => 1900 + year,
        (2, year) => 2000 + year,
        (_, year) => year,
    };
    let month = date["month"].to_ascii_lowercase();
    let month = MONTHS.iter().position(|name| *name == month)? as u32 + 1;
    let date = NaiveDate::from_ymd_opt(year, month, number("day")?)?;
    let time = date.and_hms_opt(number("hour")?, number("minute")?, number("second")?)?;
    Some(time.and_utc().timestamp())
}

/// `http.TimeFormat`.
pub fn format(seconds: i64) -> Option<String> {
    let time = DateTime::from_timestamp_secs(seconds)?;
    Some(time.format("%a, %d %b %Y %H:%M:%S GMT").to_string())
}
