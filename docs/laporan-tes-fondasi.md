# Laporan Tes Fondasi Ompong Browser

Tanggal: 23 Desember 2026 (WIB). Lingkungan: Linux (VM pengembangan),
Rust dari `~/.cargo/bin`, Python 3 + Pillow, Chromium headless shell untuk
tangkapan layar mockup. Laporan ini hanya membuktikan fondasi; bukan bukti
browser jadi.

## Hasil yang terbukti

| Pemeriksaan | Perintah | Hasil |
|---|---|---|
| Unit test core Rust | `cargo test --workspace` | **31/31 lulus**, 0 gagal (16 fondasi: tab governor 500 tab, manifest/izin ekstensi, kebijakan privasi/jaringan, JSON; 15 Ompong Shield: parser, pengecualian/important, third-party/tipe/domain, kosmetik, scriptlet registry, pengaturan per situs, penghitung, fixture YouTube/Spotify, aturan berbahaya ditolak, lookup 50 ribu aturan, daftar bawaan parse bersih, regresi audit Seno (anti-fraud bank, scriptlet global, impor tanpa kategori, selector telanjang, public suffix, same-site saudara)) |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | Lulus tanpa peringatan |
| Format | `cargo fmt --all -- --check` | Lulus |
| Validasi aset/tautan | `python3 tools/validate.py` | `validasi aset/tautan: OK` |
| Regenerasi brand | `python3 tools/generate_brand.py` | SVG/PNG/ICO + `brand-sheet.png` (1600×1120) terhasil ulang dari skrip yang sama |

## Pemeriksaan visual (dilihat langsung, bukan hanya berkas ada)

- `assets/brand/brand-sheet.png`: margin aman, semua label utuh termasuk
  `128px`; ikon 16px ditampilkan pada ukuran nyata di dalam sel terang dan
  perbesaran `16px x8` (nearest-neighbour) terbaca sebagai cincin O bercelah
  dengan segmen teal. Varian optik ukuran kecil (≤32px) diperbesar agar
  glyph mengisi tile.
- Mockup v1 krem presentasi (`desktop.png`/`mobile.png`) **ditolak Bos**
  23 Desember 2026 pukul 02.03 WIB ("terlalu ai slop dan jauh berbeda dari
  madify") dan sudah dihapus; diganti mockup v2 full-window di bawah.
- `design/mockups/v2-home.png` (1600×1000): jendela gelap full-bleed, tab
  pill + tab tidur, address pill border gradien, ikon ekstensi tersemat +
  memory pill `312 MB`, bookmark bar, wallpaper laut malam kepulauan
  orisinal, jam besar, search pill, shortcut tile gelap, pill `Tab privat`
  dan `Wallpaper`. Dibandingkan berdampingan dengan referensi Madify resmi:
  layout/rasa menempel, identitas berbeda (bulan bercelah, laut/palem,
  gradien teal-hijau; bukan gunung berapi/api).
- `design/mockups/v2-settings.png` (1600×1000): halaman Ekstensi gaya
  settings Madify — sidebar kartu gelap, menu aktif gradien, hero gradien
  biru→teal→hijau, kartu ekstensi dengan izin + RAM per ekstensi + toggle.
- `design/mockups/v2-shield.png` (1600×1000): ikon perisai + badge `27` di
  toolbar, panel Ompong Shield di atas beranda (status youtube.com, 27
  diblokir, iklan 18/pelacak 9, toggle mode agresif/cookie/fingerprint/
  HTTPS/script/embed sosial, catatan batas stream). Dilihat langsung:
  panel rapat, teks seperlunya, tidak menutupi toolbar.
- `design/mockups/v2-mobile.png` (420×900) dan `v2-light.png`
  (1600×1000, varian terang settings) dari sumber yang sama
  `design/mockups/v2.html`.

## Konsistensi strategi platform

README (EN/ID), PRD, arsitektur, core/ekstensi, dan `platform/*/README.md`
diselaraskan ke **engine adapter per OS** demi prioritas ekstensi:
WebView2 (Windows), CEF Chrome-style (Linux/macOS), Chromium/GeckoView
(Android, diputuskan spike), WKWebView + konverter subset Safari Web
Extension (iOS). Tukar tambah CEF/Chromium (disk ratusan MB, RAM di atas
webview sistem, update mesin tanggung jawab Ompong) dan gerbang spike
dinyatakan di dokumen tersebut. Tidak ada klaim "100% ekstensi jalan" di
OS mana pun.

## Belum terbukti (jangan diklaim)

- Aplikasi browser nyata yang bisa dipasang di Windows, Linux, macOS,
  Android, maupun iOS — baru fondasi core + rancangan + mockup.
- Ekstensi nyata dari Chrome Web Store terpasang dan berjalan (popup,
  badge, opsi, update) di adapter mana pun.
- Benchmark RAM/disk/kecepatan jaringan melawan Madify (atau Edge/Brave/
  Firefox) di mesin yang sama; angka RAM pada mockup adalah contoh
  tampilan.
- Ompong Shield di situs nyata: belum terintegrasi lapisan mesin per OS,
  scriptlet registry belum diimplementasikan di mesin, dan matriks uji
  YouTube/Spotify/berita/bank di `docs/ompong-shield.md` belum dijalankan.
  Angka panel mockup (27 diblokir) adalah contoh tampilan.
- Adapter Android (Chromium vs GeckoView), gerbang CEF Linux/macOS
  (ukuran terpasang, RAM idle/10 tab, notarization), konverter subset
  Safari iOS, DRM/banking/situs Indonesia, dan code signing.
