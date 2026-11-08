#!/usr/bin/env bash
# Full local verification (Linux): format, lint, tests, build.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
if command -v cargo-deny >/dev/null 2>&1; then
  cargo deny check
else
  echo "note: cargo-deny not installed, skipping license check (cargo install cargo-deny)"
fi
echo "OK"
