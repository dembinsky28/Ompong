#!/usr/bin/env bash
# Bangun shell Linux Ompong (release). Butuh Rust (cargo) di PATH atau ~/.cargo/bin.
set -euo pipefail
cd "$(dirname "$0")/../../.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -p ompong-linux
echo "Biner: target/release/ompong ($(stat -c%s target/release/ompong) byte)"
