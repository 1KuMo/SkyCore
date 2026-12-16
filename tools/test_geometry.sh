#!/usr/bin/env bash
# Deterministic solver/geometry suite; never edits the lockfile or launcher.
set -euo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
if [[ ! -f "$repo/.horizon/sdk/api/crates/horizon-mod-api/Cargo.toml" ]]; then
    echo "Missing SDK. Run: python3 tools/bootstrap_sdk.py" >&2
    exit 1
fi
cargo test --locked --manifest-path "$repo/Cargo.toml" --lib
