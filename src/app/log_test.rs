use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::Request;
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use chrono::{TimeZone, Utc};
use regex::Regex;
use serde::Deserialize;
use serde_json::json;
use tracing::Level;

use super::log::{Fields, LogrusFormat, format_line, level_name, log_fatal, log_panic};
use super::router::init_gin;
use super::testinit::{answer, set_up_service};
use crate::cron::run_recovered;
use crate::testutil::fixture;
use crate::testutil::serial;

/// What a client may send to look like the rest of the log.
const FORGED: &str =
    "x\ntime=\"2026-01-02T03:04:05Z\" level=info msg=forged\r\x1b[2K\u{2028}\u{9b}\"";
const ESCAPED: &str =
    r#"x\ntime=\"2026-01-02T03:04:05Z\" level=info msg=forged\r\x1b[2K\u2028\u009b\""#;

#[derive(Deserialize)]
struct Texts {
    logs: Vec<RecordedLine>,
}

#[derive(Deserialize)]
struct RecordedLine {
    level: String,
    message: String,
    formatted: String,
}

#[test]
fn lines_are_formatted_like_logrus() {
    let recorded: Texts = fixture::json("router/texts.json");
    let time = Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap();
    let mut invalid = 0;
    for line in recorded.logs {
        let level = match line.level.as_str() {
            "error" => Level::ERROR,
            "warning" => Level::WARN,
            "info" => Level::INFO,
            "debug" => Level::DEBUG,
            "trace" => Level::TRACE,
            level => panic!("{level}"),
        };
        // A message in Rust is always valid UTF-8.
        let Ok(message) = String::from_utf8(BASE64_STANDARD.decode(line.message).unwrap()) else {
            invalid += 1;
            continue;
        };
        let fields = Fields {
            message,
            others: Vec::new(),
        };
        let formatted = BASE64_STANDARD.decode(line.formatted).unwrap();
        let formatted = String::from_utf8(formatted).unwrap();
        assert_eq!(format_line(time, level_name(level), &fields), formatted);
    }
    assert_eq!(invalid, 10);
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The log of this thread while `body` runs.
pub(super) fn logged(body: impl FnOnce()) -> String {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .event_format(LogrusFormat)
        .with_writer(move || writer.clone());
    tracing::subscriber::with_default(subscriber.finish(), body);
    String::from_utf8(log.0.lock().unwrap().clone()).unwrap()
}

/// Every line has the format of logrus, and nothing in it moves the cursor of a terminal.
fn assert_is_not_forged(log: &str) {
    let line = Regex::new(
        r#"^time="\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(Z|[+-]\d\d:\d\d)" level=\w+( \w+=([\w./@^+-]+|"([^"\\]|\\.)*"))+$"#,
    )
    .unwrap();
    assert!(!log.is_empty() && log.ends_with('\n'));
    for each in log.trim_end_matches('\n').split('\n') {
        assert!(line.is_match(each), "{each:?}");
        assert!(!each.chars().any(char::is_control), "{each:?}");
        assert!(!each.contains("Z\" level=info msg=forged"), "{each:?}");
    }
}

#[test]
fn the_input_of_a_login_cannot_forge_a_line() {
    let _service = set_up_service();
    let engine = Arc::new(init_gin().unwrap());
    // The log is only that of this thread, so the handler has to run on it.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let body = json!({"client_id": FORGED, "input": FORGED, "verify_code": FORGED});
    let request = Request::post("/api/account/login")
        .header("Host", "example.com")
        .header("Content-Type", "application/json");
    let request = request.body(Body::from(body.to_string())).unwrap();

    let log = logged(|| {
        let answer = runtime.block_on(answer(&engine, "203.0.113.7:1234", request));
        assert_eq!(answer.status, 401);
    });

    assert_is_not_forged(&log);
    // Two warnings with the input, and the record of the login with the input and the client.
    assert_eq!(log.matches(ESCAPED).count(), 4, "{log}");
    assert_eq!(log.lines().count(), 3, "{log}");
}

#[test]
fn a_field_of_a_library_cannot_forge_a_line() {
    let log = logged(|| tracing::warn!(peer = FORGED, reason = ?Some(1), "{FORGED}"));

    assert_is_not_forged(&log);
    assert!(log.ends_with(&format!(
        " level=warning msg=\"{ESCAPED}\" peer=\"{ESCAPED}\" reason=\"Some(1)\"\n"
    )));
}

#[test]
fn a_fatal_error_has_the_level_of_logrus() {
    let log = logged(|| log_fatal("a b"));

    assert_is_not_forged(&log);
    assert!(log.ends_with(" level=fatal msg=\"a b\"\n"), "{log}");
}

#[test]
fn a_panic_in_a_cron_job_cannot_forge_a_line() {
    let round = async {
        if true {
            panic!("{FORGED}");
        }
        Ok(())
    };
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    let runtime = runtime.unwrap();

    let log = logged(|| runtime.block_on(run_recovered("cron.Job", round)));

    assert_is_not_forged(&log);
    assert!(
        log.ends_with(&format!(
            " level=error msg=\"cron.Job: Recovered r: {ESCAPED}\"\n"
        )),
        "{log}"
    );
}

/// Other tests may panic meanwhile, so only what this one prints is looked at.
#[test]
fn a_panic_is_one_line() {
    let _serial = serial();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(log_panic));
    let log = logged(|| {
        let result = std::panic::catch_unwind(|| panic!("{FORGED}"));
        assert!(result.is_err());
    });
    std::panic::set_hook(previous);

    assert_is_not_forged(&log);
    assert_eq!(log.lines().count(), 1, "{log}");
    assert!(
        log.contains("level=error msg=\"panic: src/app/log_test.rs:"),
        "{log}"
    );
    assert!(log.ends_with(&format!("{ESCAPED}\"\n")), "{log}");
}
