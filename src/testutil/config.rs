//! Compares the loaded config with what Go loads from the same ini files.
//! Regenerate the expected values with `tools/export-fixtures config`.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use super::serial;
use crate::configutil::{CONFIG, init_viper};
use crate::gocompat::error::Result;

const FIXTURES: [&str; 7] = [
    "docs_config_00-config.template",
    "docs_config_01-config.docker",
    "docs_config_02-config.run",
    "docs_config_03-config.local-docker",
    "docs_examples_etc_go-pttbbs_production",
    "docs_examples_etc_pttbbs-backend_production",
    "testcase_test",
];

#[derive(Deserialize)]
struct Fixture {
    ini: String,
    packages: BTreeMap<String, Package>,
}

#[derive(Deserialize)]
struct Package {
    error: String,
    vars: BTreeMap<String, Value>,
}

/// Loads every ini file of the repository and checks all variables of a Go package:
/// `assert_loads_like_go("db", init_config, config_vars, reset_config_vars);`.
pub fn assert_loads_like_go(
    package: &str,
    init_config: impl Fn() -> Result<()>,
    config_vars: fn() -> BTreeMap<String, Value>,
    reset_config_vars: fn(),
) {
    let _serial = serial();
    let mut failures = Vec::new();
    for name in FIXTURES {
        let text = std::fs::read(format!("tests/fixtures/config/{name}.json")).unwrap();
        let fixture: Fixture = serde_json::from_slice(&text).unwrap();
        let expected = &fixture.packages[package];

        reset_config_vars();
        init_viper(&fixture.ini).unwrap();
        let error = init_config().err().map(|e| e.to_string());
        let vars = config_vars();

        if error.clone().unwrap_or_default() != expected.error {
            failures.push(format!(
                "{} error: go {:?}, rust {error:?}",
                fixture.ini, expected.error
            ));
        }
        let names = expected.vars.keys().chain(vars.keys());
        for name in names.collect::<std::collections::BTreeSet<_>>() {
            let (go, rust) = (expected.vars.get(name), vars.get(name));
            if go != rust {
                failures.push(format!("{} {name}: go {go:?}, rust {rust:?}", fixture.ini));
            }
        }
    }
    reset_config_vars();
    CONFIG.replace(None);
    crate::pttbbs::configutil::CONFIG.replace(None);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
