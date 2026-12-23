#!/usr/bin/env bash
# Buat dist/Ompong-0.1.0-linux-x64.tar.gz dari biner release.
# Mesin Chromium TIDAK dibundel (ratusan MB); syarat mesin ada di README-uji.txt.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -p ompong-linux

NAME="Ompong-0.1.0-linux-x64"
STAGE="dist/$NAME"
rm -rf "$STAGE" "dist/$NAME.tar.gz"
mkdir -p "$STAGE/contoh-ekstensi" "$STAGE/uji"
cp target/release/ompong "$STAGE/ompong"
cp platform/linux/app/README-uji.txt "$STAGE/README-uji.txt"
cp platform/linux/app/ompong.desktop "$STAGE/ompong.desktop"
cp platform/linux/app/install.sh "$STAGE/install.sh"
cp assets/brand/ompong-icon-256.png "$STAGE/ompong-icon-256.png"
cp LICENSE "$STAGE/LICENSE"
cp platform/linux/app/tests/fixture-ext/manifest.json \
   platform/linux/app/tests/fixture-ext/content.js \
   platform/linux/app/tests/fixture-ext/popup.html \
   "$STAGE/contoh-ekstensi/"
cp platform/linux/app/tests/e2e.py platform/linux/app/tests/shot.py \
   platform/linux/app/tests/real_https.py "$STAGE/uji/"
cp -r platform/linux/app/tests/fixture-ext "$STAGE/uji/fixture-ext"
cat > "$STAGE/jalankan.sh" <<'EOF'
#!/usr/bin/env bash
# Jalankan Ompong dan buka jendela shell di browser bawaan.
exec "$(dirname "$0")/ompong" --open "$@"
EOF
chmod +x "$STAGE/ompong" "$STAGE/jalankan.sh" "$STAGE/install.sh"
(cd "$STAGE" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS)
tar -czf "dist/$NAME.tar.gz" -C dist "$NAME"
echo "Paket: dist/$NAME.tar.gz ($(stat -c%s "dist/$NAME.tar.gz") byte)"
sha256sum "dist/$NAME.tar.gz"
tar -tzf "dist/$NAME.tar.gz"
