//! Compares texts with those that `tools/export-fixtures router` has recorded.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use axum::http::StatusCode;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use chrono::{DateTime, Utc};
use serde::Deserialize;

use super::logger::Access;
use super::mime::{GLOBS_FILES, type_by_extension};
use super::sniff::detect_content_type;
use crate::testutil::fixture::json;

#[derive(Deserialize)]
struct Texts {
    accesses: Vec<RecordedAccess>,
    sniffs: Vec<Sniff>,
    types: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct RecordedAccess {
    status: u16,
    latency: u64,
    client_ip: String,
    method: String,
    path: String,
    formatted: String,
}

#[derive(Deserialize)]
struct Sniff {
    content: String,
    r#type: String,
}

fn texts() -> Texts {
    json("router/texts.json")
}

fn bytes(text: &str) -> Vec<u8> {
    BASE64_STANDARD.decode(text).unwrap()
}

#[test]
fn the_access_log_is_like_go() {
    let time: DateTime<Utc> = "2026-01-02T03:04:05.678901234Z".parse().unwrap();
    let accesses = texts().accesses;
    assert!(accesses.len() > 80);
    for each in accesses {
        let access = Access {
            status: StatusCode::from_u16(each.status).unwrap(),
            latency: Duration::from_nanos(each.latency),
            client_ip: &each.client_ip,
            method: &each.method,
            path: &bytes(&each.path),
        };
        assert_eq!(access.format(time), each.formatted);
    }
}

#[test]
fn the_type_of_a_content_is_like_go() {
    let sniffs = texts().sniffs;
    assert!(sniffs.len() > 90);
    for each in sniffs {
        let content = bytes(&each.content);
        let shown = String::from_utf8_lossy(&content);
        assert_eq!(detect_content_type(&content), each.r#type, "{shown:?}");
    }
}

#[test]
fn the_type_of_an_extension_is_like_go() {
    // Go was recorded with them. Without them, both versions read other files.
    assert!(
        GLOBS_FILES.iter().any(|file| Path::new(file).exists()),
        "this test needs the MIME types of the system: install the package shared-mime-info"
    );
    let types = texts().types;
    assert!(types.len() > 60);
    for (extension, expected) in types {
        let content_type = type_by_extension(&extension).unwrap_or_default();
        assert_eq!(content_type, expected, "{extension}");
    }
}
