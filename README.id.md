<p align="center"><img src="assets/brand/ompong-app-icon.svg" width="128" alt="Ikon Ompong Browser"></p>

<h1 align="center">Ompong Browser</h1>

<p align="center"><b>Ringan di RAM. Tertutup untuk pelacak.</b></p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="docs/PRD.md">Dokumen rancangan</a> ·
  <a href="docs/arsitektur-performa-jaringan.md">Arsitektur</a> ·
  <a href="benchmarks/README.md">Rencana benchmark</a>
</p>

[Mockup beranda](design/mockups/v2.html) · [Panel Shield](design/mockups/v2.html)

**Ompong** adalah browser kecil yang sedang dibangun untuk pengguna
dengan tab sangat banyak dan perangkat terbatas. Tujuannya: tab latar
ditidurkan lalu dikeluarkan dari RAM, iklan dan pelacak diblokir sejak
awal, ekstensi dipasang dengan izin lengkap berbahasa manusia, tanpa akun
wajib dan tanpa telemetri Ompong. Yang sudah ada hari ini dinyatakan per
OS di bawah — beberapa tujuan itu belum terbukti.

> **Status: paket uji 0.1.0 Windows/Linux/Android; macOS/iOS baru
> fondasi. Belum rilis final.** Core Rust lintas platform teruji, shell
> Linux di atas mesin Chromium sistem, shell Windows native WebView2, dan
> aplikasi Android WebView sudah ada sebagai paket uji (status jujur per
> OS: `dist/README-uji.txt`, bukti: [docs/bukti-fungsi.md](docs/bukti-fungsi.md)).
> Windows dan Android belum punya bukti runtime di perangkat asli,
> macOS/iOS belum dikompilasi, dan belum ada klaim performa sebelum
> benchmark di [benchmarks/](benchmarks/README.md) membuktikannya melawan
> Madify, Edge, Brave, dan Firefox di mesin yang sama.

## Engine adapter dan batas platform yang jujur

Satu core Rust bersama, satu engine adapter per OS, dipilih demi dukungan
ekstensi — bukan satu mesin dipaksakan ke semua OS:

| OS | Yang ada di 0.1.0 | Ekstensi yang jujur |
|---|---|---|
| Windows | Shell Rust native + kode host WebView2 (zip uji; belum ada bukti runtime Windows asli) | Host `AddBrowserExtension` WebView2 + dialog izin tertulis dan teruji unit, belum pernah berhasil dieksekusi di Windows; belum bisa pasang langsung dari Chrome Web Store (.crx manual), ikon/popup/badge toolbar belum ada |
| Linux | Shell Rust mengendalikan Chromium sistem lewat CDP (mesin tidak dibundel; belum jendela native, bukan CEF) | Subset unpacked MV3/MV2 sendiri saja: content script, popup, badge, `chrome.storage.local`, `runtime.sendMessage`, `tabs.query`. Belum service worker, belum Chrome Web Store; content script di isolated world per-ekstensi |
| macOS | Fondasi Swift WKWebView + zip placeholder berlabel; belum dikompilasi (wajib Mac) | Baru kode subset content-script, belum terkompilasi; bukan CEF, bukan ekstensi Chrome |
| Android | Aplikasi Java + WebView sistem (APK debug-signed; belum bukti runtime perangkat) | Ekstensi Chrome/Web Store tidak bisa jalan di WebView sistem; hanya Shield bawaan + userscript |
| iOS | Fondasi SwiftUI/WKWebView; tidak ada artefak, belum dikompilasi | Baru kode subset Safari Web Extension; ekstensi Chrome tidak bisa berjalan apa adanya |

Tukar tambahnya dinyatakan terang-terangan: belum ada build CEF dan belum
ada pasang langsung dari Chrome Web Store di OS mana pun hari ini.
"Super ringan" adalah target benchmark, bukan janji, dan tidak ada OS
yang diklaim "100% ekstensi jalan" sebelum matriks kompatibilitas di
perangkat asli membuktikannya.

## Kenapa ringan

- Shell native; mesin web belum menyala sebelum situs pertama dibuka.
- Tab governor: maksimal 8 renderer hidup di mode Hemat, tidur setelah
  30 detik, discard setelah 10 menit, restore sesi lazy untuk 100–500 tab.
- **Ompong Shield**, pemblokir bawaan seperti Brave Shields: engine filter
  Rust orisinal (indeks domain, keputusan deklaratif/native), panel per
  situs dengan jumlah diblokir, mode agresif, cookie pihak ketiga,
  fingerprint, naikkan HTTPS, script, dan embed sosial. Tanpa IPC per
  permintaan ke host dan tanpa script berinterval. Batas jujurnya di
  [docs/ompong-shield.md](docs/ompong-shield.md) — iklan first-party/SSAI
  di dalam stream tidak selalu bisa dipisah.
- Tanpa umpan berita, kripto, shopping, AI sidebar, atau layanan promosi.
  Tanpa VPN bawaan; pasang ekstensi VPN pilihanmu bila perlu.

## Target privasi dan keamanan (rancangan, belum semua terimplementasi)

Tracking prevention Strict, izin situs default ditolak, HTTPS-only untuk
situs publik, pencarian DuckDuckGo dengan saran daring mati, data lokal
terenkripsi, update bertanda tangan, dan verifikasi tanda tangan ekstensi
(CRX3) dengan dialog izin lengkap — termasuk izin opsional dan tidak dikenal.

## Isi repo

| Path | Isi |
|---|---|
| `crates/ompong-core/` | Core Rust lintas platform teruji: tab governor, manifest/izin ekstensi, kebijakan privasi/jaringan, engine filter Ompong Shield |
| `platform/` | Rencana shell dan checklist spike per OS |
| `docs/` | PRD, arsitektur, sistem ekstensi, spesifikasi desain, rubrik audit |
| `design/mockups/` | Mockup HTML orisinal dan tangkapan layar |
| `assets/filters/` | Daftar filter bawaan Ompong Shield (kurasi sendiri, daftar awal) |
| `assets/brand/` | Logo SVG/PNG/ICO dan brand sheet |
| `benchmarks/` | Rencana dan harness benchmark yang adil |

## Bangun dan tes core

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Berkontribusi

Lihat [CONTRIBUTING.md](CONTRIBUTING.md). Laporan keamanan:
[SECURITY.md](SECURITY.md).

## Atribusi

Ompong dikembangkan dari konsep **Madify** dan **Brave Shields**, dinyatakan
terbuka agar pembaca dapat membandingkannya dengan referensinya:

- **Madify** — shell native Rust yang ringan, tab latar yang
  ditidurkan/dikeluarkan dari RAM, memory pill, dan tampilan gelap imersif.
  Repositori: [madriztra/Madify](https://github.com/madriztra/Madify) dan
  [madriztra/Madify-Source](https://github.com/madriztra/Madify-Source)
  (lisensi MIT).
- **Brave Shields** — pemblokiran iklan dan pelacak bawaan per situs,
  dikembangkan lebih lanjut di sini sebagai Ompong Shield.
  Repositori: [brave/brave-browser](https://github.com/brave/brave-browser)
  dan [brave/adblock-rust](https://github.com/brave/adblock-rust)
  (`adblock-rust` berlisensi MPL-2.0).

Ompong **bukan** fork resmi Madify atau Brave dan bukan afiliasi atau pihak
yang didukung (endorsement) oleh kedua proyek maupun penulisnya. Tidak ada
kode, aset, logo, atau wallpaper Madify/Brave yang disalin; engine dan
implementasi Ompong orisinal. Semua nama dan merek pihak ketiga adalah merek
dagang milik pemiliknya masing-masing, dan lisensi pihak ketiga akan
dihormati serta dicantumkan bila kelak ada komponen semacam itu yang dipakai.
Pernyataan lengkap: [docs/ATTRIBUTION.md](docs/ATTRIBUTION.md).

## Lisensi

MIT — lihat [LICENSE](LICENSE). Pemilik proyek dapat mengubahnya sebelum
rilis publik pertama.
