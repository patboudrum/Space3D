#!/usr/bin/env bash
# Release tag <-> workspace version guard (P10.3, ADR-0214).
# Usage:  ./scripts/release-version.sh v0.0.1     prints the version when the tag is "v<workspace version>", fails otherwise.
#         ./scripts/release-version.sh            prints the workspace version.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version *= *"\([0-9]*\.[0-9]*\.[0-9]*\)".*/\1/p' Cargo.toml | head -n 1)
[ -n "$version" ] || { echo "workspace version not found in Cargo.toml" >&2; exit 1; }
if [ $# -ge 1 ]; then
  [ "$1" = "v$version" ] || { echo "tag '$1' does not match the workspace version (expected v$version): bump Cargo.toml or retag" >&2; exit 1; }
fi
echo "$version"
