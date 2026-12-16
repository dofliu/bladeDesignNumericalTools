#!/usr/bin/env bash
# Full WTSim verification gate. All steps must pass before a change is merged.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== 1/5 format";  cargo fmt --all -- --check
echo "== 2/5 lint";    cargo clippy --workspace --all-targets -q -- -D warnings
echo "== 3/5 tests";   cargo test --workspace -q
echo "== 4/5 refdata"; scripts/fetch-refdata.sh
echo "== 5/5 V&V";     cargo run -q -p wts-vv --release
echo "verify: OK"
