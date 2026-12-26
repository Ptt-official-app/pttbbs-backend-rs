//! Compares every operation with what Go produced for the same input.
//! Regenerate the expected values with `tools/export-fixtures gocompat`.

mod types;

use std::collections::BTreeMap;

use mongodb::bson::Bson;
use serde::Deserialize;
use serde_json::Value;

use super::bson::{EMBEDDED_DOCUMENT, RawValue};
use super::{GoValue, MAX_DEPTH, Slice, binding, bson, json, query, time};
use types::{Defaults, Inner, Nested, NoTags, Oidc, Optional, Required, RequiredOuter, Scalars};

#[derive(Deserialize)]
struct Fixtures {
    cases: Vec<Case>,
    times: Vec<TimeCase>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Case {
    op: String,
    r#type: String,
    input: String,
    body: String,
    error: String,
    json: String,
    bson: String,
    query: String,
    json_error: String,
    bson_error: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TimeCase {
    layout: String,
    value: String,
    location: String,
    error: String,
    unix: i64,
    nano: i64,
    format: String,
}

fn fixtures() -> Fixtures {
    let text = std::fs::read("tests/fixtures/gocompat/cases.json").unwrap();
    serde_json::from_slice(&text).unwrap()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn new_value(name: &str) -> Box<dyn GoValue> {
    match name {
        "Inner" => Box::<Inner>::default(),
        "Scalars" => Box::<Scalars>::default(),
        "Optional" => Box::<Optional>::default(),
        "Nested" => Box::<Nested>::default(),
        "NoTags" => Box::<NoTags>::default(),
        "Required" => Box::<Required>::default(),
        "RequiredOuter" => Box::<RequiredOuter>::default(),
        "Defaults" => Box::<Defaults>::default(),
        "Oidc" => Box::<Oidc>::default(),
        "Ints" => Box::<Slice<isize>>::default(),
        "Any" => Box::<Value>::default(),
        "String" => Box::<String>::default(),
        "Float64" => Box::<f64>::default(),
        "Float32" => Box::<f32>::default(),
        other => panic!("unknown type {other}"),
    }
}

fn error_text<E: ToString>(result: Result<(), E>) -> String {
    result.err().map_or_else(String::new, |e| e.to_string())
}

fn run(case: &Case, value: &mut dyn GoValue) -> String {
    let input = unhex(&case.input);
    let text = || String::from_utf8(input.clone()).unwrap();
    match case.op.as_str() {
        "json" => error_text(json::from_slice(&input, value)),
        "bind_json" => error_text(binding::bind_json(&input, value)),
        "bind_query" => error_text(binding::bind_query(&text(), value)),
        "bind_form" => error_text(binding::bind_form(&text(), &unhex(&case.body), value)),
        "bind_uri" => {
            let params: BTreeMap<String, Vec<String>> = serde_json::from_slice(&input).unwrap();
            let params = params.iter().map(|(k, v)| (k.as_str(), v[0].as_str()));
            error_text(binding::bind_uri(params, value))
        }
        "bson" => error_text(value.bson_decode(RawValue {
            element_type: EMBEDDED_DOCUMENT,
            data: &input,
        })),
        other => panic!("unknown operation {other}"),
    }
}

fn differences(case: &Case) -> Vec<String> {
    let mut value = new_value(&case.r#type);
    let error = run(case, value.as_mut());
    let mut differences = Vec::new();
    let mut compare = |what: &str, actual: String, expected: String| {
        if actual != expected {
            differences.push(format!(
                "  {what}\n    go:   {expected}\n    rust: {actual}"
            ));
        }
    };
    compare("error", error, case.error.clone());
    let show = |bytes: &[u8]| bytes.escape_ascii().to_string();
    match json::to_vec(value.as_ref()) {
        Ok(json) => compare("json", show(&json), show(&unhex(&case.json))),
        Err(error) => compare("json_error", error.to_string(), case.json_error.clone()),
    }
    if !case.bson_error.is_empty() {
        let result = bson::to_raw_document(value.as_ref()).map(drop);
        compare("bson_error", error_text(result), case.bson_error.clone());
    }
    if !case.bson.is_empty() {
        let raw = bson::to_raw_document(value.as_ref()).unwrap();
        compare("bson", show(raw.as_bytes()), show(&unhex(&case.bson)));
        // docs/differences.md: invalid UTF-8 leaves in query strings as U+FFFD.
        let expected = case.query.replace("%FF", "%EF%BF%BD");
        compare(
            "query",
            query::encode(&query::values(value.as_ref())),
            expected,
        );
    }
    differences
}

#[test]
fn values_are_decoded_and_encoded_like_go() {
    let cases = fixtures().cases;
    let mut failures = Vec::new();
    for case in &cases {
        let differences = differences(case);
        if !differences.is_empty() {
            failures.push(format!(
                "{} {} {}\n{}",
                case.op,
                case.r#type,
                unhex(&case.input).escape_ascii(),
                differences.join("\n")
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

#[test]
fn times_are_parsed_like_go() {
    for case in fixtures().times {
        let location = case.location.parse().unwrap();
        let name = format!("{:?} as {:?} in {location}", case.value, case.layout);
        match time::parse(&case.layout, &case.value, location) {
            Ok(parsed) => {
                assert_eq!(case.error, "", "{name}");
                assert_eq!(parsed.unix(), case.unix, "{name}");
                assert_eq!(parsed.unix_nano(), case.nano, "{name}");
                assert_eq!(parsed.format_rfc3339_nano(), case.format, "{name}");
            }
            Err(error) => assert_eq!(error.to_string(), case.error, "{name}"),
        }
    }
}

#[test]
fn documents_survive_a_round_trip() {
    let source = br#"{"items":[{"a":1},null],"names":["x"],"bytes":"AP8=","time":"2020-01-02T03:04:05.678Z","any":{"b":[1,"x"]}}"#;
    let mut value = Nested::default();
    json::from_slice(source, &mut value).unwrap();

    let raw = bson::to_raw_document(&value).unwrap();
    let from_raw = bson::from_raw_document::<Nested>(&raw).unwrap();
    assert_eq!(json::to_string(&from_raw), json::to_string(&value));

    let document = bson::to_document(&value).unwrap();
    let from_document = bson::from_document::<Nested>(&document).unwrap();
    assert_eq!(json::to_string(&from_document), json::to_string(&value));
}

/// Tokio's worker threads have 2 MiB of stack. An overflow aborts the test process.
fn on_a_small_stack(test: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().stack_size(2 * 1024 * 1024);
    thread.spawn(test).unwrap().join().unwrap();
}

fn nested_json(levels: usize) -> [String; 2] {
    [
        "[".repeat(levels) + &"]".repeat(levels),
        r#"{"a":"#.repeat(levels) + "1" + &"}".repeat(levels),
    ]
}

fn nested_bson(levels: usize) -> Vec<u8> {
    let mut document = b"\x05\0\0\0\0".to_vec();
    for _ in 1..levels {
        let mut outer = Vec::new();
        bson::write_document(&mut outer, |out| {
            bson::write_element_with(out, b"v", |out| {
                out.extend_from_slice(&document);
                Ok(EMBEDDED_DOCUMENT)
            })
        })
        .unwrap();
        document = outer;
    }
    document
}

#[test]
fn values_of_the_deepest_level_do_not_overflow_the_stack() {
    on_a_small_stack(|| {
        for text in nested_json(MAX_DEPTH) {
            let mut value = Value::Null;
            json::from_slice(text.as_bytes(), &mut value).unwrap();
            assert_eq!(json::to_string(&value.clone()).unwrap(), text);

            let mut any = Bson::Null;
            json::from_slice(text.as_bytes(), &mut any).unwrap();
            assert_eq!(any, bson::to_bson(&value).unwrap());
            // Numbers are doubles, which extended JSON writes in the same way.
            assert_eq!(json::to_string(&any.clone()).unwrap(), text);
        }
        let data = nested_bson(MAX_DEPTH);
        let raw = RawValue {
            element_type: EMBEDDED_DOCUMENT,
            data: &data,
        };
        let mut any = Bson::Null;
        any.bson_decode(raw).unwrap();
        assert_eq!(bson::to_raw_document(&any).unwrap().as_bytes(), data);
        let mut value = Value::Null;
        value.bson_decode(raw).unwrap();
        assert_eq!(bson::to_raw_document(&value).unwrap().as_bytes(), data);
    });
}

#[test]
fn deeper_values_are_errors_in_every_direction() {
    on_a_small_stack(|| {
        for levels in [MAX_DEPTH + 1, 1000, 10_000] {
            for text in nested_json(levels) {
                let error = format!("invalid character '{}' exceeded max depth", &text[..1]);
                let mut value = Value::Null;
                let result = json::from_slice(text.as_bytes(), &mut value);
                assert_eq!(result.unwrap_err().to_string(), error);
                let result = json::from_stream(text.as_bytes(), &mut Bson::Null);
                assert_eq!(result.unwrap_err().to_string(), error);

                // Go accepts this depth in fields that it skips, and so does the port.
                let unknown = format!(r#"{{"unknown":{},"a":5}}"#, &text[1..text.len() - 1]);
                if text.starts_with('[') {
                    let mut inner = Inner::default();
                    json::from_slice(unknown.as_bytes(), &mut inner).unwrap();
                    assert_eq!(inner.a, 5);
                }
            }

            let data = nested_bson(levels);
            let raw = RawValue {
                element_type: EMBEDDED_DOCUMENT,
                data: &data,
            };
            let error = "exceeded max depth";
            assert_eq!(error_text(Bson::Null.bson_decode(raw)), error);
            assert_eq!(error_text(Value::Null.bson_decode(raw)), error);

            let mut value = Value::Null;
            let mut any = Bson::Null;
            for _ in 0..levels {
                value = Value::Array(vec![value]);
                any = Bson::Array(vec![any]);
            }
            let encoded = |value: &dyn GoValue| {
                let results = [
                    json::to_vec(value).map(drop),
                    bson::to_bson(value).map(drop),
                ];
                results.map(error_text)
            };
            assert_eq!(encoded(&value), [error, error]);
            assert_eq!(encoded(&any), [error, error]);
            // No decoder makes such a value, and dropping it would recurse.
            std::mem::forget((value, any));
        }
    });
}

#[test]
fn a_duration_is_added_to_a_time() {
    for (time, nanos, expected) in [
        ("2025-01-01T00:00:00.999999999Z", 1, "2025-01-01T00:00:01Z"),
        ("2025-01-01T00:00:00Z", -1, "2024-12-31T23:59:59.999999999Z"),
        (
            "2025-01-01T00:00:00.5Z",
            1_500_000_000,
            "2025-01-01T00:00:02Z",
        ),
        (
            "2025-01-01T00:00:00.5+08:00",
            -1_500_000_000,
            "2024-12-31T23:59:59+08:00",
        ),
    ] {
        let parsed = super::time::parse(super::time::RFC3339, time, chrono_tz::Tz::UTC).unwrap();
        let sum = parsed + super::Duration(nanos);
        assert_eq!(sum.format_rfc3339_nano(), expected, "{time} {nanos}");
    }
}
