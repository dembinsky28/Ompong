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

**Ompong** adalah browser kecil dan cepat yang sedang dibangun untuk pengguna
dengan tab sangat banyak dan perangkat terbatas: tab latar ditidurkan lalu
dikeluarkan dari RAM, iklan dan pelacak diblokir sejak awal, ekstensi Chrome
Web Store dipasang langsung dengan izin lengkap berbahasa manusia, tanpa akun
wajib dan tanpa telemetri Ompong.

> **Status: fase 2 — kode shell Windows + verifier CRX3, belum browser yang dapat dipasang.** Rancangan, logo, core Rust
> lintas platform yang teruji, dan shell prototipe Chromium yang benar-benar
> jalan sudah ada; buktinya di [docs/bukti-fungsi.md](docs/bukti-fungsi.md)
> (`./tests/e2e/run.sh`). Belum ada browser native yang bisa dipasang, dan belum ada
> klaim performa sebelum benchmark di [benchmarks/](benchmarks/README.md)
> membuktikannya melawan Madify, Edge, Brave, dan Firefox di mesin yang sama.

## Engine adapter dan batas platform yang jujur

Satu core Rust bersama, satu engine adapter per OS, dipilih demi dukungan
ekstensi — bukan satu mesin dipaksakan ke semua OS:

| OS | Engine adapter | Ekstensi yang jujur dijanjikan |
|---|---|---|
| Windows | WebView2 (Chromium) + shell Rust native | Manifest V3 dari Chrome Web Store, UI toolbar/popup/izin buatan Ompong |
| Linux | CEF Chrome-style / shell Chromium | Ekstensi Chrome lewat lapisan Chrome; kompatibilitas dibuktikan per ekstensi |
| macOS | CEF Chrome-style / shell Chromium | Ekstensi Chrome lewat lapisan Chrome; kompatibilitas dibuktikan per ekstensi |
| Android | Berbasis Chromium atau GeckoView (diputuskan spike) | Target: WebExtensions/ekstensi ala Chrome yang bisa dipasang; WebView sistem saja tidak bisa |
| iOS | WKWebView (wajib App Store) + konverter Safari Web Extension | Hanya subset hasil konversi; ekstensi Chrome tidak bisa berjalan apa adanya |

Tukar tambahnya dinyatakan terang-terangan: CEF/Chromium di Linux dan macOS
memakan disk jauh lebih besar (ratusan MB terpasang) dan RAM lebih besar
daripada webview sistem, dan Ompong wajib merilis update keamanan mesinnya
sendiri. Itu harga ekstensi Chrome sungguhan di OS tersebut; tab governor
dan shell native menjaga RAM, tetapi "super ringan" di OS itu adalah target
benchmark, bukan janji. Gerbang spike (ukuran terpasang, RAM idle/10 tab,
ekstensi nyata, kecepatan update) menentukan adapter mana yang dirilis.
Tidak ada OS yang diklaim "100% ekstensi jalan" sebelum matriks
kompatibilitas membuktikannya.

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
