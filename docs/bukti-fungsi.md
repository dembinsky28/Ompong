# Bukti Fungsi Ompong Browser

Dihasilkan otomatis oleh `tests/e2e/run.sh` pada 2026-12-22T19:38:15.274Z.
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
