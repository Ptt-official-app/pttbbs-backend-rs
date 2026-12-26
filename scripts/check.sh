#!/usr/bin/env bash
# Everything that must pass before a merge. It needs MongoDB and Redis, see scripts/test-env, and Go
# with the source of the Go version, see tools/export-fixtures.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
if [[ -z ${PTTBBS_TEST_SLOT:-} ]]; then
    exec "$root/scripts/test-env" "$root/scripts/check.sh"
fi
cd "$root"

cargo fmt --check
tools/export-fixtures schema-binary
export GO_SCHEMA_TEST=$root/target/export-fixtures/schema.test
tools/export-fixtures oidcop-binary
export GO_OIDCOP_TEST=$root/target/export-fixtures/oidcop.test
cargo clippy --locked --all-targets --features go-compat -- -D warnings
source tools/go-reference
"$GO" -C tools/compare test ./...

export PTTBBS_TEST_CASE_LOG=$CARGO_TARGET_DIR/cases.log
: >"$PTTBBS_TEST_CASE_LOG"
cargo test --locked --features go-compat
scripts/test-parity "$PTTBBS_TEST_CASE_LOG"
