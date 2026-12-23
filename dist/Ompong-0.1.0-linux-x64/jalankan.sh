#!/usr/bin/env bash
# Jalankan Ompong dan buka jendela shell di browser bawaan.
exec "$(dirname "$0")/ompong" --open "$@"
