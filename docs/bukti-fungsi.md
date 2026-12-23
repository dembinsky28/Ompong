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

- Shell native Windows (WebView2), Linux/macOS (CEF), Android, iOS — prototipe ini shell web di Chromium Linux.
- Ekstensi asli dari Chrome Web Store (CRX3, update, native messaging) — yang terbukti ekstensi unpacked MV3 contoh.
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
| Windows x64 | `dist/Ompong-0.1.0-windows-x64.zip` (Ompong.exe 598.528 B + WebView2Loader.dll + README-uji + SHA256SUMS) | 387.056 B | `f142a4779bf6a9c8c115bdc73ad74082e16c4d8274259d5181682447a725cd8d` (exe `2ebd3495c6b4a2cc6e79d34d103858ff48ab9afee490adcae853b62a1e809ba3`) | Build release windows-gnu, PE32+ GUI x86-64, ikon/metadata tertanam, DLL hanya sistem + WebView2Loader, Wine 9 smoke: beranda gelap tampil (`dist/bukti/windows-wine-home.png`), proses hidup | Runtime Windows asli + WebView2 Runtime, navigasi/Shield/ekstensi/unduhan/privat di Windows Bos, SmartScreen (belum code-signed) |
| Linux x64 | `dist/Ompong-0.1.0-linux-x64.tar.gz` | 451.074 B | `ed359d3c9ce3f1467e72a5012ecbbc0fd1a61a5d200ca0c81d9321acf50813e2` | Shell Rust + Chromium CDP, E2E fixture 54/54, screenshot beranda/Shield/ekstensi, RAM terukur di UI | Jendela native GTK/CEF, mesin headed desktop, situs nyata, AppImage |
| Android | `dist/Ompong-0.1.0-android.apk` (debug signed) | 74.317 B | `e383a3f0d93041742a1ba238a98a6b062b7c0afc8e57555162c29d5061aec8f7` | Unit test Shield/alamat 31/31, aapt2/apksigner v2+v3/zipalign lulus | Runtime emulator (tanpa KVM) dan HP Bos; ekstensi Chrome tidak didukung WebView |
| macOS | `dist/Ompong-0.1.0-macos-placeholder.zip` (struktur .app, executable placeholder berlabel) | 173.384 B | `a992f3a85229a0de9fb3766a0b4a534cf210cbd0477f8c061c0ddc328ffea701` | Swift WKWebView tertulis, konverter Shield 264 aturan, check plist/JSON/struktur lulus | Kompilasi/runtime/notarization wajib Mac |
| iOS | Proyek SwiftUI/WKWebView + Safari Web Extension subset di `platform/ios/` | — | — | Check struktur/manifest/aturan lulus | Build/simulator/App Store wajib Mac/Xcode + persetujuan Apple |

Regresi: `cargo test --workspace` 57 core + 2 bin + 1 linux + 15 windows
lulus, clippy `-D warnings` bersih, `cargo fmt --check` bersih,
`tools/validate.py` OK, E2E prototipe 25/25, E2E Linux 54/54.

Audit Seno (`docs/audit-seno-paket-0.1.0.md`): 52/100, TAHAN sebagai
"semua OS siap". Perbaikan sesudah audit: token ekstensi Linux
ber-scope sempit (tidak membuka API shell), README Windows dikoreksi
(ekstensi belum ada), LICENSE masuk zip Windows, README payung
`dist/README-uji.txt` + hash semua artefak, macOS diganti nama
placeholder. Sisa gerbang: runtime Windows/Android asli, beranda
Linux semockup, kompilasi macOS/iOS di Mac.
