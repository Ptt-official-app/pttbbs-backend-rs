//! The log in the text format of logrus without a terminal: `time="..." level=info msg="..."`. What
//! comes from a client cannot begin another line or hide one, because everything unusual is escaped.

use std::fmt::{self, Debug, Write};
use std::panic::PanicHookInfo;

use chrono::{DateTime, Local, SecondsFormat, TimeZone};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::registry::LookupSpan;

use crate::gocompat::strconv::quote;

/// Sends the log and the messages of panics to the standard error.
pub fn init_log() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .event_format(LogrusFormat)
        .init();
    std::panic::set_hook(Box::new(log_panic));
}

/// The target of a message after which the program ends.
const FATAL: &str = "fatal";

/// `logrus.Fatal`, but the caller ends the program.
pub(super) fn log_fatal(message: impl fmt::Display) {
    tracing::error!(target: FATAL, "{message}");
}

pub(super) fn log_panic(panic: &PanicHookInfo<'_>) {
    let payload = panic.payload_as_str().unwrap_or("unknown panic");
    match panic.location() {
        Some(location) => tracing::error!("panic: {location}: {payload}"),
        None => tracing::error!("panic: {payload}"),
    }
}

/// `logrus.TextFormatter`.
#[derive(Debug, Clone, Copy)]
pub struct LogrusFormat;

impl<S, N> FormatEvent<S, N> for LogrusFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        _context: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let mut fields = Fields::default();
        event.record(&mut fields);
        let level = match event.metadata() {
            metadata if metadata.target() == FATAL => "fatal",
            metadata => level_name(*metadata.level()),
        };
        writer.write_str(&format_line(Local::now(), level, &fields))
    }
}

/// The backend only logs messages. Some libraries add other fields.
#[derive(Debug, Default)]
pub(super) struct Fields {
    pub(super) message: String,
    pub(super) others: Vec<(&'static str, String)>,
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let value = format!("{value:?}");
        if field.name() == "message" {
            self.message = value;
        } else {
            self.others.push((field.name(), value));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.record_debug(field, &format_args!("{value}"));
    }
}

pub(super) fn level_name(level: Level) -> &'static str {
    match level {
        Level::ERROR => "error",
        Level::WARN => "warning",
        Level::INFO => "info",
        Level::DEBUG => "debug",
        Level::TRACE => "trace",
    }
}

pub(super) fn format_line<Tz: TimeZone<Offset: fmt::Display>>(
    time: DateTime<Tz>,
    level: &str,
    fields: &Fields,
) -> String {
    let time = time.to_rfc3339_opts(SecondsFormat::Secs, true);
    let mut line = format!("time=\"{time}\" level={level}");
    let message = Some(("msg", &fields.message)).filter(|(_, message)| !message.is_empty());
    let others = fields.others.iter().map(|(name, value)| (*name, value));
    for (name, value) in message.into_iter().chain(others) {
        // Writing to a string does not fail.
        let _ = write!(line, " {name}={}", quote_if_needed(value));
    }
    line.push('\n');
    line
}

fn quote_if_needed(value: &str) -> String {
    let is_plain = |c: u8| c.is_ascii_alphanumeric() || b"-._/@^+".contains(&c);
    if !value.is_empty() && value.bytes().all(is_plain) {
        value.to_string()
    } else {
        quote(value)
    }
}
