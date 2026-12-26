//! The access log: `gin.Logger`.

use std::io::Write;

use axum::http::StatusCode;
use chrono::{DateTime, Local, TimeZone};

use crate::gocompat::Duration;
use crate::gocompat::strconv::quote_bytes;

/// Where the lines go. Each has its line break.
pub type Output = Box<dyn Fn(&str) + Send + Sync>;

pub fn standard_output() -> Output {
    Box::new(|line| {
        // A closed output is no reason to fail a request.
        let _ = std::io::stdout().lock().write_all(line.as_bytes());
    })
}

/// A line of the log.
#[derive(Debug)]
pub struct Access<'a> {
    pub status: StatusCode,
    pub latency: std::time::Duration,
    pub client_ip: &'a str,
    pub method: &'a str,
    /// The unescaped path with the query as it came. The client decides what is in it.
    pub path: &'a [u8],
}

impl Access<'_> {
    pub fn format<Tz: TimeZone<Offset: std::fmt::Display>>(&self, time: DateTime<Tz>) -> String {
        format!(
            "[GIN] {} | {} | {:>8} | {:>15} | {:<7}  {}\n",
            time.format("%Y/%m/%d - %H:%M:%S"),
            self.status.as_u16(),
            truncate(self.latency),
            self.client_ip,
            self.method,
            quote_bytes(self.path),
        )
    }

    pub fn write(&self, output: &Output) {
        output(&self.format(Local::now()));
    }
}

/// Fewer digits for longer times.
fn truncate(latency: std::time::Duration) -> Duration {
    const MICROSECOND: u128 = 1_000;
    const MILLISECOND: u128 = 1_000 * MICROSECOND;
    const SECOND: u128 = 1_000 * MILLISECOND;
    let nanoseconds = latency.as_nanos();
    let unit = match nanoseconds {
        n if n > 60 * SECOND => 10 * SECOND,
        n if n > SECOND => 10 * MILLISECOND,
        n if n > MILLISECOND => 10 * MICROSECOND,
        _ => 1,
    };
    Duration(i64::try_from(nanoseconds - nanoseconds % unit).unwrap_or(i64::MAX))
}
