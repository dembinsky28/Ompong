# Bukti Fungsi Ompong Browser

Dihasilkan otomatis oleh `tests/e2e/run.sh` pada 2026-12-23T03:14:59.358Z.
Shell prototipe dijalankan di Chromium headless nyata; permintaan jaringan
dicegat lewat CDP Fetch dan keputusan blokir/izin diminta ke biner Rust
`ompong-tools` (ompong-core) dengan daftar `assets/filters/ompong-default.txt`.
Halaman fixture `youtube.com`/`open.spotify.com` disajikan harness dari
server uji lokal lewat CDP Fetch.fulfillRequest — meniru pola iklannya,
**bukan** situs asli.
Kosmetik dan content script disuntikkan harness lewat CDP sebagaimana engine adapter native kelak melakukannya; keputusan selector/izin tetap dari Rust core.

Hasil: **25/25 lulus**.

| Fungsi | Hasil | Bukti/cara uji |
|---|---|---|
| Shell prototipe jalan di Chromium | LULUS | http://127.0.0.1:8931 |
| Address bar/navigate ke situs uji lokal | LULUS |  |
| Tab baru | LULUS |  |
| Ganti tab | LULUS |  |
| Back/forward | LULUS | http://127.0.0.1:8931/site/home -> http://127.0.0.1:8931/site/page2 |
| Reload benar-benar memuat ulang | LULUS | hit page2 3->4 |
| Bookmark tersimpan | LULUS |  |
| Riwayat tercatat | LULUS | ["http://127.0.0.1:8931/site/home","http://127.0.0.1:8931/site/page2"] |
| Unduhan berkas uji | LULUS | Berkas uji unduhan Ompong Browser.
Jika berkas ini terunduh, |
| Pengaturan tersimpan setelah reload shell | LULUS |  |
| Mode privat tidak mencatat riwayat | LULUS | 3->3 |
| Governor Rust memutuskan discard tab lama | LULUS | [{"action":"discard","id":2},{"action":"suspend","id":3}] |
| Tab latar ditidurkan governor | LULUS | state=suspended |
| Tab latar lama di-discard dari RAM (iframe dilepas) | LULUS |  |
| Shield memblokir permintaan iklan/pelacak fixture YouTube | LULUS | https://googlesyndication.com/ad.png [\|\|googlesyndication.com^] \| https://doubleclick.net/ad.js [\|\|doubleclick.net^] \| https://www.google-analytics.com/analytics.js [\|\|google-analytics.com^] \| https://youtube.com/pagead/ads [\|\|youtube.com/pagead/] \| https://youtube.com/ptracking [\|\|you |
| Script iklan tidak berjalan di halaman fixture | LULUS | __adLoaded=false |
| Kosmetik Shield menyembunyikan slot iklan fixture | LULUS | display=none, 24 selector dari Rust |
| Panel Shield tampil dengan penghitung nyata | LULUS | {"ads":4,"trackers":1,"total":5} |
| Shield dimatikan per situs: iklan fixture kembali tampil | LULUS | __adLoaded=true, display=inline |
| Shield memblokir permintaan iklan fixture Spotify | LULUS | https://doubleclick.net/ad.js [\|\|doubleclick.net^] \| https://open.spotify.com/ads/banner [\|\|open.spotify.com/ads/] |
| Kosmetik Shield menyembunyikan slot iklan Spotify fixture | LULUS | display=none |
| Ekstensi unpacked MV3 terpasang (manifest divalidasi Rust core) | LULUS | {"installResult":{"ok":true,"name":"Ompong Contoh","permissions":["storage","activeTab","https://youtube.com/*"],"result":{"ok":true,"name":"Ompong Contoh","version":"1.0.0","manifestVersion":3,"hasPopup":true,"permissions":[{"key":"https://youtube.com/*","label":"Mengakses https://youtube.com/*","r |
| Badge + popup ekstensi tampil | LULUS |  |
| Content script ekstensi bekerja di halaman fixture | LULUS |  |
| Tutup tab | LULUS |  |

Tangkapan layar bukti: `tests/e2e/evidence/shield-panel.png`,
`tests/e2e/evidence/extension.png`, `tests/e2e/evidence/shell-home.png`.
Laporan mesin: `tests/e2e/report.json`.

## Belum terbukti

- Runtime asli per OS: Windows/WebView2 di Windows nyata, Android di
  perangkat, kompilasi macOS/iOS di Mac; Linux belum jendela native dan
  bukan CEF (shell Rust + Chromium sistem via CDP, mesin tidak dibundel).
- Ekstensi asli dari Chrome Web Store (pasang langsung, update, native
  messaging) di OS mana pun — yang terbukti subset unpacked MV3/MV2 Linux
  dan host WebView2 Windows tertulis+unit test (belum dieksekusi).
- Pemblokiran di YouTube/Spotify asli, termasuk iklan first-party/SSAI di dalam stream.
- Benchmark RAM/disk/kecepatan melawan Madify/Edge/Brave/Firefox.
- DRM/Widevine, perbankan, pemerintah, Google Workspace/Microsoft 365.
- Code signing, update bertanda tangan, sinkronisasi, pengelola kata sandi.

## Paket uji 0.1.0 semua OS (23 Desember 2026)

Gerbang SOP Tim Ompong: arah/spesifikasi penerimaan di depan, pelaksana uji
sendiri, audit Seno, pemeriksaan pemimpin berdampingan mockup v2/Madify.
Bos bukan penguji pertama; yang hanya bisa dibuktikan di perangkat Bos
dicatat terpisah dan tidak diklaim lulus.

| OS | Paket | Ukuran | SHA-256 | Terbukti di VM | Belum terbukti |
|---|---|---:|---|---|---|
| Windows x64 | `dist/Ompong-0.1.0-windows-x64.zip` (Ompong.exe 833.536 B + WebView2Loader.dll + README-uji + LICENSE + SHA256SUMS) | 505.742 B | `cfae438ca4cf4895ca9280c4f48c1e33345e2230e7e914dc68fd5b8350c21a1b` | Build release windows-gnu, PE32+ GUI, visual mockup v2 (bulan bercelah+glow, dither tanpa pita, palem/perahu/pantulan, placeholder, ikon terbaca) Wine screenshot `dist/bukti/windows-wine-home.png`, host ekstensi AddBrowserExtension+dialog izin+daftar/hapus kode+unit test, halaman ekstensi Wine `windows-wine-extensions.png` | Runtime Windows/WebView2 asli (Wine+Fixed Runtime resmi gagal 0x80000003, bukti `windows-wine-webview2-gagal.png`), navigasi/Shield/ekstensi/unduhan/privat jalan, SmartScreen |
| Linux x64 | `dist/Ompong-0.1.0-linux-x64.tar.gz` | 466.130 B | `8d46d0e4846847aec02082f17def11647dd9f93afe8264da201c88ea3bc0fa83` | Beranda mockup v2, E2E 70/70 dari paket ekstrak (termasuk regresi keamanan ekstensi re-audit temuan 1-2), Shield/privat/unduhan/ekstensi subset, install.sh .desktop absolut teruji path ber-spasi, HTTPS nyata example.com lulus (proxy+CA VM) | Wikipedia selesai-muat (timeout 60 dtk), YouTube/Spotify, jendela native, benchmark, isolated world content script |
| Android | `dist/Ompong-0.1.0-android.apk` (debug signed) | 82.941 B | `21d8e342bdd8e02ee22508d3a62b031faff89b2a17973cb69f28085f6df14dd9` | Unit test 36/36, aapt2/apksigner/zipalign, cleartext mati kecuali localhost, mixed content NEVER_ALLOW, SSL tanpa lanjut, cookie sesi privat dibersihkan, adaptive icon | Runtime emulator/HP Bos; ekstensi Chrome tidak didukung WebView; DOM storage privat berbagi dengan tab biasa dan tidak dibersihkan saat privat ditutup |
| macOS | `dist/Ompong-0.1.0-macos-placeholder.zip` | 173.249 B | `c00d455145df5366fe1ebc543dff580e2d2b13cac3e6a1a2bd65f173e8a8eb0b` | Swift WKWebView, project.yml XcodeGen, checker diperkuat lulus (swiftc SKIP: toolchain tak ada), konverter Shield 264 aturan | Kompilasi/runtime/notarization wajib Mac |
| iOS | Proyek SwiftUI/WKWebView + Safari Web Extension subset di `platform/ios/` | — | — | Check struktur/manifest/aturan lulus | Build/simulator/App Store wajib Mac/Xcode + persetujuan Apple |

Regresi: `cargo test --workspace` 57 core + 2 bin + 4 linux + 26 windows
lulus, clippy `-D warnings` bersih, `cargo fmt --check` bersih,
`tools/validate.py` OK, E2E prototipe 25/25, E2E Linux 70/70 dari paket
ekstrak (memori 5 tab fixture terukur 294 MB).

Audit Seno (`docs/audit-seno-paket-0.1.0.md`): 52/100, TAHAN sebagai
"semua OS siap". Re-audit (`docs/audit-seno-paket-0.1.0-reaudit.md`):
59/100, syarat "lolos audit bagus 100%" tidak terpenuhi. Perbaikan
sesudah audit awal: host ekstensi Windows tertulis
(`AddBrowserExtension` + dialog izin + daftar/hapus, unit test; belum
pernah dieksekusi di Windows asli), LICENSE masuk zip Windows, README
payung `dist/README-uji.txt` + hash semua artefak, macOS diganti nama
placeholder, beranda Windows/Linux disamakan mockup v2, launcher
install.sh absolut, keamanan Android diperketat. Perbaikan sesudah
re-audit temuan 1-2 (Critical traversal `/ext/` + token bersama):
`serve_ext_file` menolak path absolut/double-slash/`..` dan mewajibkan
berkas kanonis di dalam folder ekstensi (symlink keluar ditolak), token
ekstensi per-ekstensi terikat id (impersonasi storage/berkas ekstensi
lain 403), popup UI memakai token per-ekstensi bukan token sesi penuh;
regresi unit Linux 4/4 + E2E keamanan 9 pemeriksaan di dalam 70/70.
Sisa gerbang: runtime Windows/Android asli, kompilasi macOS/iOS di Mac,
uji situs nyata lanjutan Linux (Wikipedia/YouTube/Spotify), benchmark
RAM vs pembanding, isolated world content script Linux.
