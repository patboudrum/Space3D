#!/usr/bin/env bash
# Generates the third-party licence notices shipped with the installers (P10.3, ADR-0214).
# Usage:  ./scripts/notices.sh            Output: out/THIRD_PARTY_LICENSES.txt  (git-ignored)
# Needs:  cargo install cargo-about --locked --features cli   (build tool, not a dependency)
# Fails when a dependency has a licence outside about.toml `accepted` (keep it in step with deny.toml).
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo-about >/dev/null || { echo "cargo-about not found: cargo install cargo-about --locked --features cli" >&2; exit 1; }
mkdir -p out
cargo about generate --locked packaging/notices/third-party.txt.hbs -o out/THIRD_PARTY_LICENSES.txt
# Sanity: the file must really list the crates and the licence texts, not be an empty template.
lines=$(wc -l < out/THIRD_PARTY_LICENSES.txt)
[ "$lines" -gt 1000 ] && grep -q "Permission is hereby granted" out/THIRD_PARTY_LICENSES.txt \
  && grep -q "Apache License" out/THIRD_PARTY_LICENSES.txt \
  || { echo "out/THIRD_PARTY_LICENSES.txt looks incomplete ($lines lines)" >&2; exit 1; }
echo "OK: out/THIRD_PARTY_LICENSES.txt ($lines lines)"
