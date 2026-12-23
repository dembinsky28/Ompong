#!/bin/sh
# Bangun Ompong.app NYATA di Mac (butuh Xcode/Swift). Di Linux script ini
# sengaja berhenti: paket dist/*.app.zip dari VM hanya struktur + placeholder.
set -eu
if [ "$(uname)" != "Darwin" ]; then
  echo "build-app.sh hanya jalan di macOS dengan Xcode." >&2
  exit 1
fi
cd "$(dirname "$0")"
swift build -c release
APP="build/Ompong.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp ".build/release/Ompong" "$APP/Contents/MacOS/Ompong"
cp Resources/Info.plist "$APP/Contents/Info.plist"
cp Resources/shield-content-rules.json Resources/ompong-default.txt \
   "$APP/Contents/Resources/"
[ -f Resources/AppIcon.icns ] && cp Resources/AppIcon.icns "$APP/Contents/Resources/"
printf 'APPL????' > "$APP/Contents/PkgInfo"
# Tanda tangan ad-hoc lokal; notarization butuh akun Apple Developer.
codesign --force --deep --sign - --entitlements Ompong.entitlements "$APP"
echo "Jadi: $APP (belum dinotarisasi)"
