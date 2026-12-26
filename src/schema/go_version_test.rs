//! Lets the Go and the Rust version read what the other one stored, and start on the same database
//! in both orders. `scripts/check.sh` builds the Go tests and runs these with the feature
//! `go-compat`.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::comment_owner_test::{read_owner, write_owner};
use super::go_compat_test::{assert_same_text, index_ages, indexes};
use super::go_values_test::{read_state, set_lifetimes, write_state};
use super::init::prepare;
use super::testinit::setup_test;
use crate::db;
use crate::testutil::{block_on, fixture, mongo_database, mongo_dbname};

/// Runs a test of `tools/schema/compat_test.go` on the databases of this run.
fn run_go(test: &str, secrets_file: &Path) {
    let binary = std::env::var("GO_SCHEMA_TEST")
        .expect("GO_SCHEMA_TEST is not set: run the feature go-compat through scripts/check.sh");
    let output = Command::new(binary)
        .args(["-test.v", "-test.run", &format!("^{test}$")])
        .env("RUST_SECRETS_FILE", secrets_file)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains(&format!("--- PASS: {test}")),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn secrets_file() -> PathBuf {
    std::env::temp_dir().join(format!("{}-secrets.json", mongo_dbname()))
}

#[test]
fn go_reads_what_rust_wrote() {
    let _state = setup_test();
    let _lifetimes = set_lifetimes();
    let file = secrets_file();
    let secrets = block_on(write_state());
    std::fs::write(&file, serde_json::to_string(&secrets).unwrap()).unwrap();
    run_go("TestRustRead", &file);
    std::fs::remove_file(file).unwrap();
}

#[test]
fn rust_reads_what_go_wrote() {
    let _state = setup_test();
    let _lifetimes = set_lifetimes();
    let file = secrets_file();
    run_go("TestRustWrite", &file);
    let secrets = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    std::fs::remove_file(file).unwrap();
    block_on(read_state(&secrets));
}

#[test]
fn both_versions_keep_the_bytes_of_a_comment_owner() {
    let file = secrets_file();
    {
        let _state = setup_test();
        block_on(write_owner());
        run_go("TestRustReadCommentOwner", &file);
    }
    let _state = setup_test();
    run_go("TestRustWriteCommentOwner", &file);
    block_on(read_owner());
}

#[test]
fn go_keeps_the_indexes_of_rust() {
    let _state = setup_test();
    let (before, ages) = block_on(async { (indexes().await, index_ages().await) });
    run_go("TestRustInit", &secrets_file());
    block_on(async {
        assert_same_text(&indexes().await, &before);
        assert_eq!(index_ages().await, ages);
    });
}

#[test]
fn rust_keeps_the_indexes_of_go() {
    let _state = setup_test();
    block_on(async { mongo_database().await.drop().await.unwrap() });
    run_go("TestRustInit", &secrets_file());
    let (before, ages) = block_on(async { (indexes().await, index_ages().await) });
    assert_same_text(&before, &fixture::document("schema/indexes.json"));

    // `init` connects only once in a process, so this starts with a connection of its own.
    block_on(async {
        let client = db::Client::new("mongodb", "127.0.0.1", 27017, mongo_dbname())
            .await
            .unwrap();
        prepare(&client).await.unwrap();
        assert_same_text(&indexes().await, &before);
        assert_eq!(index_ages().await, ages);
    });

    run_go("TestRustInit", &secrets_file());
    block_on(async {
        assert_same_text(&indexes().await, &before);
        assert_eq!(index_ages().await, ages);
    });
}
