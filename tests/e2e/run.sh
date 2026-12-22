#!/usr/bin/env bash
# Satu perintah bukti fungsi Ompong: bangun Rust core lalu E2E Chromium.
set -euo pipefail
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build -q --bin ompong-tools
node tests/e2e/run.mjs
