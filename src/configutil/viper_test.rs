use std::collections::BTreeMap;

use serde::Deserialize;

use super::Viper;
use crate::gocompat::base64::Encoding;

#[derive(Deserialize)]
struct Case {
    text: String,
    error: String,
    values: BTreeMap<String, Value>,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Value {
    string: String,
    bool: bool,
    int: isize,
    int64: i64,
    float64: f64,
}

fn value(viper: &Viper, key: &str) -> Value {
    let (prefix, idx) = key.split_once('.').unwrap();
    Value {
        string: viper.get_string(prefix, idx).unwrap(),
        bool: viper.get_bool(prefix, idx).unwrap(),
        int: viper.get_int(prefix, idx).unwrap(),
        int64: viper.get_int64(prefix, idx).unwrap(),
        float64: viper.get_float64(prefix, idx).unwrap(),
    }
}

/// The expected values come from `tools/export-fixtures config`.
#[test]
fn ini_files_are_read_like_go() {
    let cases = std::fs::read("tests/fixtures/config/viper.json").unwrap();
    let cases: Vec<Case> = serde_json::from_slice(&cases).unwrap();
    let mut failures = Vec::new();
    for case in &cases {
        let text = Encoding::Std.decode(case.text.as_bytes()).unwrap();
        let (error, values) = match Viper::read_config(&text) {
            Ok(viper) => {
                let values = viper.keys().map(|key| (key.into(), value(&viper, key)));
                (String::new(), values.collect())
            }
            Err(error) => (error.to_string(), BTreeMap::new()),
        };
        if error != case.error || values != case.values {
            failures.push(format!(
                "{}\n  go:   {:?} {:?}\n  rust: {error:?} {values:?}",
                text.escape_ascii(),
                case.error,
                case.values
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
