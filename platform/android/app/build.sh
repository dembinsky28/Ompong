#!/usr/bin/env bash
# Build APK debug Ompong Android tanpa Gradle/AndroidX:
# aapt2 (res+manifest+assets) -> javac -> d8 -> zipalign -> apksigner.
# Butuh: JDK 17 (javac/keytool) dan Android SDK (build-tools 35, platform 35).
set -euo pipefail
cd "$(dirname "$0")"
APP_DIR="$(pwd)"
REPO_DIR="$(cd ../../.. && pwd)"
SDK="${ANDROID_HOME:-$HOME/Android/Sdk}"
BT="$SDK/build-tools/35.0.0"
ANDROID_JAR="$SDK/platforms/android-35/android.jar"
OUT_APK="${1:-$REPO_DIR/dist/Ompong-0.1.0-android.apk}"
BUILD="$APP_DIR/build"
mkdir -p "$BUILD/classes" "$BUILD/dex" "$(dirname "$OUT_APK")"

if ! command -v javac >/dev/null && [ -x "$HOME/toolchains/jdk/bin/javac" ]; then
  export PATH="$HOME/toolchains/jdk/bin:$PATH"
fi
command -v javac >/dev/null || { echo "javac tidak ditemukan; pasang JDK 17" >&2; exit 1; }
[ -f "$ANDROID_JAR" ] || { echo "android.jar tidak ada: $ANDROID_JAR" >&2; exit 1; }

# Samakan daftar filter dari sumber repo (satu sumber kebenaran)
mkdir -p assets/filters
cp "$REPO_DIR/assets/filters/ompong-default.txt" assets/filters/ompong-default.txt

echo "== aapt2 compile+link =="
"$BT/aapt2" compile --dir res -o "$BUILD/res.zip"
"$BT/aapt2" link -o "$BUILD/unsigned.apk" \
  -I "$ANDROID_JAR" \
  --manifest AndroidManifest.xml \
  -A assets \
  "$BUILD/res.zip"

echo "== javac =="
find src -name '*.java' > "$BUILD/sources.txt"
javac -source 17 -target 17 -encoding UTF-8 \
  -classpath "$ANDROID_JAR" \
  -d "$BUILD/classes" @"$BUILD/sources.txt"

echo "== d8 =="
"$BT/d8" --min-api 26 --lib "$ANDROID_JAR" \
  --output "$BUILD/dex" $(find "$BUILD/classes" -name '*.class')

echo "== masukkan classes.dex =="
cp "$BUILD/unsigned.apk" "$BUILD/with-dex.apk"
(cd "$BUILD/dex" && zip -q "$BUILD/with-dex.apk" classes.dex)

echo "== zipalign + tanda tangan debug =="
"$BT/zipalign" -f -p 4 "$BUILD/with-dex.apk" "$BUILD/aligned.apk"
KEYSTORE="$BUILD/debug.keystore"
if [ ! -f "$KEYSTORE" ]; then
  keytool -genkeypair -keystore "$KEYSTORE" -storepass android -keypass android \
    -alias ompong-debug -keyalg RSA -keysize 2048 -validity 3650 \
    -dname "CN=Ompong Debug,O=Ompong,C=ID" >/dev/null 2>&1
fi
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-pass pass:android --key-pass pass:android \
  --out "$OUT_APK" "$BUILD/aligned.apk"
"$BT/apksigner" verify --verbose "$OUT_APK"
"$BT/zipalign" -c -p 4 "$OUT_APK" && echo "zipalign: OK"
echo "APK: $OUT_APK"
ls -l "$OUT_APK"
sha256sum "$OUT_APK"
