#!/usr/bin/env bash
# Unit test JVM untuk logika Shield + Urls (tanpa Android/emulator).
set -euo pipefail
cd "$(dirname "$0")"
if ! command -v javac >/dev/null && [ -x "$HOME/toolchains/jdk/bin/javac" ]; then
  export PATH="$HOME/toolchains/jdk/bin:$PATH"
fi
REPO_DIR="$(cd ../../.. && pwd)"
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
javac -encoding UTF-8 -d "$OUT" \
  src/id/sangdapa/ompong/Shield.java \
  src/id/sangdapa/ompong/Urls.java \
  test/id/sangdapa/ompong/ShieldTest.java
java -cp "$OUT" id.sangdapa.ompong.ShieldTest \
  "$REPO_DIR/assets/filters/ompong-default.txt"
