#!/usr/bin/env bash
# Local/CI build: checks, tests, release build. Builds the Tauri bundle if src-tauri/ exists.
# Usage: scripts/build.sh [--skip-checks]
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" != "--skip-checks" ]; then
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
fi

if [ -f src-tauri/tauri.conf.json ]; then
  [ -f package.json ] && { [ -f package-lock.json ] && npm ci || npm install; }
  cargo install tauri-cli --version "^2" --locked 2>/dev/null || true
  cargo tauri build
else
  cargo build --workspace --release
fi
