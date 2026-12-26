//! Tests of `scripts/test-parity`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

struct Suite {
    dir: PathBuf,
}

impl Suite {
    /// `a/TestA` with two subtests ran, `b/TestB` is pending and `b/TestC` is an exception.
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("go-tests")).unwrap();
        fs::create_dir_all(dir.join("exceptions")).unwrap();
        let suite = Suite { dir };
        suite.write("go-tests/a.txt", "a/TestA\na/TestA/#00\na/TestA/#01\n");
        suite.write("go-tests/b.txt", "b/TestB\nb/TestC\n");
        suite.write("pending.txt", "b/TestB\n");
        suite.write("exceptions/b.txt", "b/TestC Go only\n");
        suite.write("cases.log", "a/TestA/#00\na/TestA/#01\na/TestA\n");
        suite
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.dir.join(name), text).unwrap();
    }

    fn run(&self) -> (bool, String) {
        let output = Command::new(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/test-parity"))
            .arg(self.dir.join("cases.log"))
            .env("PTTBBS_PARITY_DIR", &self.dir)
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        (output.status.success(), text)
    }

    fn assert_fails_with(&self, message: &str, case: &str) {
        let (success, output) = self.run();
        assert!(!success, "{output}");
        let expected = format!("test-parity: {message}:\n  {case}\n");
        assert!(output.contains(&expected), "{output}");
    }
}

#[test]
fn every_test_is_accounted_for() {
    let (success, output) = Suite::new("complete").run();
    assert!(success, "{output}");
    assert_eq!(
        output,
        "test-parity: 5 Go tests: 3 ran, 1 pending, 1 exceptions\n"
    );
}

#[test]
fn nothing_has_to_be_pending() {
    let suite = Suite::new("nothing-pending");
    suite.write("pending.txt", "");
    suite.write("cases.log", "a/TestA/#00\na/TestA/#01\na/TestA\nb/TestB\n");
    let (success, output) = suite.run();
    assert!(success, "{output}");
    assert_eq!(
        output,
        "test-parity: 5 Go tests: 4 ran, 0 pending, 1 exceptions\n"
    );
}

#[test]
fn a_test_that_did_not_run_fails() {
    let suite = Suite::new("missing");
    suite.write("cases.log", "a/TestA/#00\na/TestA\n");
    suite.assert_fails_with("did not run and is not in pending.txt", "a/TestA/#01");
}

#[test]
fn a_misspelled_test_fails() {
    let suite = Suite::new("misspelled");
    suite.write("cases.log", "a/TestA/#00\na/TestA/#1\na/TestA\n");
    suite.assert_fails_with("did not run and is not in pending.txt", "a/TestA/#01");
    suite.assert_fails_with("ran, but is not a test of the Go version", "a/TestA/#1");
}

#[test]
fn the_same_name_in_another_package_does_not_count() {
    let suite = Suite::new("other-package");
    suite.write("go-tests/b.txt", "b/TestB\nb/TestC\nb/TestA\n");
    suite.assert_fails_with("did not run and is not in pending.txt", "b/TestA");
}

#[test]
fn a_ported_test_must_leave_pending() {
    let suite = Suite::new("ported");
    suite.write("pending.txt", "a/TestA/#01\nb/TestB\n");
    suite.assert_fails_with("ran, so it must be removed from pending.txt", "a/TestA/#01");
}

#[test]
fn pending_and_exceptions_must_be_go_tests() {
    let suite = Suite::new("unknown");
    suite.write("pending.txt", "b/TestB\nb/TestX\n");
    suite.write("exceptions/b.txt", "b/TestC Go only\nb/TestY Go only\n");
    suite.assert_fails_with(
        "in pending.txt, but is not a test of the Go version",
        "b/TestX",
    );
    suite.assert_fails_with(
        "in exceptions/, but is not a test of the Go version",
        "b/TestY",
    );
}

#[test]
fn an_exception_needs_a_reason_and_must_not_run() {
    let suite = Suite::new("exception");
    suite.write("exceptions/b.txt", "a/TestA Go only\nb/TestC\n");
    suite.assert_fails_with("in exceptions/, but ran or is in pending.txt", "a/TestA");
    suite.assert_fails_with("in exceptions/ without a reason", "b/TestC");
}
