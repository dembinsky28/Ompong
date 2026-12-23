#!/usr/bin/env bash
# Pasang launcher desktop Ompong dari folder hasil ekstrak paket.
#
# Berkas ompong.desktop bawaan paket adalah TEMPLATE (Exec/Icon berupa
# placeholder) karena path absolut folder ekstrak baru diketahui di komputer
# pengguna. Skrip ini menulis ompong.desktop yang benar — Exec dan Icon
# menunjuk berkas nyata di folder ini — ke folder aplikasi pengguna:
#   ${XDG_DATA_HOME:-~/.local/share}/applications/ompong.desktop
# (timpah tujuan dengan OMPONG_DESKTOP_DIR untuk pengujian).
#
# Pakai: ./install.sh [--print|--uninstall]
set -euo pipefail

DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
BIN="$DIR/ompong"
ICON="$DIR/ompong-icon-256.png"
APP_DIR="${OMPONG_DESKTOP_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/applications}"
DESKTOP="$APP_DIR/ompong.desktop"

# Kutip satu argumen Exec sesuai Desktop Entry Specification:
# bungkus tanda kutip ganda, escape \ " $ ` di dalamnya.
exec_quote() {
  printf '"%s"' "$(printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/\$/\\$/g' -e 's/`/\\`/g')"
}

desktop_content() {
  cat <<EOF
[Desktop Entry]
Type=Application
Name=Ompong Browser
Comment=Browser ringan dengan Ompong Shield dan ekstensi Chrome (subset)
Exec=$(exec_quote "$BIN") --open %u
Icon=$ICON
Terminal=false
Categories=Network;WebBrowser;
MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;
StartupNotify=true
EOF
}

case "${1:-}" in
  --print)
    desktop_content
    exit 0
    ;;
  --uninstall)
    rm -f "$DESKTOP"
    echo "Launcher dihapus: $DESKTOP"
    exit 0
    ;;
  "" ) ;;
  * )
    echo "Pakai: $0 [--print|--uninstall]" >&2
    exit 2
    ;;
esac

if [ ! -f "$BIN" ] || [ ! -f "$ICON" ]; then
  echo "Berkas ompong/ompong-icon-256.png tidak ditemukan di $DIR." >&2
  echo "Jalankan install.sh dari folder hasil ekstrak paket Linux Ompong." >&2
  exit 1
fi

chmod +x "$BIN"
[ -f "$DIR/jalankan.sh" ] && chmod +x "$DIR/jalankan.sh"
mkdir -p "$APP_DIR"
desktop_content > "$DESKTOP"
chmod 644 "$DESKTOP"
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
echo "Launcher terpasang: $DESKTOP"
echo "  Exec=$(exec_quote "$BIN") --open %u"
echo "  Icon=$ICON"
