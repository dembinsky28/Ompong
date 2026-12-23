# ompong-windows — shell Windows Ompong Browser

Aplikasi Rust native Windows orisinal: Win32 custom-frame + GDI untuk
chrome-nya, WebView2 Evergreen sebagai mesin web. Tampilan gelap mengikuti
`design/mockups/v2.html`: tab pill, address bar pill gradien, bookmark bar,
memory pill, ikon Shield + ekstensi, beranda wallpaper/jam/search/shortcut.

## Arsitektur

- `src/model.rs`, `src/layout.rs`, `src/theme.rs` — logika murni
  (`forbid(unsafe_code)`), teruji di Linux: tab/sesi lazy, resolusi
  URL-vs-pencarian + kebijakan core, pengaturan, unduhan, geometri/hit-test,
  palet/wallpaper.
- `src/platform/` — satu-satunya tempat `unsafe` (tiap blok berkomentar
  SAFETY), hanya `cfg(windows)`:
  - `mod.rs` jendela/input/aksi/persistensi,
  - `paint.rs` penggambaran GDI double-buffered,
  - `webview.rs` environment + controller WebView2 per tab hidup, event,
    filter Shield, unduhan, suspend/discard.
- Di non-Windows binary adalah stub jujur (exit 2 + pesan), bukan klaim jalan.
  Dependensi `windows`/`webview2-com` hanya untuk target Windows.

## Perilaku

- **Lazy start mesin**: beranda/pengaturan/unduhan native; environment
  WebView2 baru dibuat pada navigasi web pertama. Restore sesi = metadata
  tab tidur (kartu Resume), mesin tidak jalan saat aplikasi dibuka.
- **Tab governor** dari `ompong-core` (timer 5 detik): suspend sungguhan
  (`TrySuspend`) lalu discard (controller `Close`) sesuai batas renderer
  hidup/anggaran RAM/idle di Pengaturan → Performa. Tab aktif, bersuara,
  dan yang sedang mengunduh dilindungi. Perkiraan RAM renderer heuristik
  150 MB/tab hidup (belum pengukuran per proses).
- **Navigasi**: back/forward/reload-stop/home, address/search (http publik
  dinaikkan ke https, `javascript:` diblokir, skema eksternal tidak dibuka
  diam-diam), tab baru dari `window.open`, pintasan Ctrl+T/W/L/R/J,
  Ctrl+Shift+N, Ctrl+Tab, Alt+←/→, F5 — termasuk saat fokus di halaman
  (accelerator WebView2) dan di address bar.
- **Asal navigasi dibedakan** (`model::resolve_input(..., typed_by_user)`):
  hanya ketikan address/search bar yang `typed=true`. URL dari halaman
  (`window.open`), bookmark/shortcut, dan sesi restore memakai `typed=false`
  sehingga `file:`, `chrome-extension:`, `moz-extension:`, dan `ompong://`
  dari sumber itu ditolak (bukan sekadar ditanyakan — shell belum punya
  dialog konfirmasi maupun host ekstensi). Handler `NavigationStarting`
  menerapkan keputusan yang sama (`model::page_navigation`) ke tautan dan
  redirect tingkat atas: http publik/downgrade dibatalkan lalu dinaikkan ke
  https (redirect https→http berputar ke target yang sama akhirnya
  diblokir), skema eksternal dibatalkan, dan `LaunchingExternalUriScheme`
  selalu dibatalkan. Navigasi yang dimulai aplikasi dari URL yang sudah
  lolos resolusi model (mis. `file:` yang diketik eksplisit) diizinkan
  handler tepat sekali; muat ulang halaman yang sedang tampil juga diizinkan.
  Pengecualian sadar dari jawaban `AskUser` core: `blob:` diizinkan karena
  isinya dibuat halaman itu sendiri dan tidak memberi akses berkas lokal.
  Handler ini tingkat atas saja; navigasi subframe (`FrameNavigationStarting`)
  dan izin subframe belum dipasang.
- **Privasi WebView2**: password autosave dan general autofill mati
  (`ICoreWebView2Settings4`, cadangan `ICoreWebView2Profile6`), DevTools mati
  di build release (hidup di debug), web message dan host objects mati,
  `PermissionRequested` selalu `DENY`, pencegahan pelacakan profil Strict
  (`ICoreWebView2Profile3`). Semua API ini tersedia di webview2-com 0.39 —
  tidak ada yang hilang dari binding; yang bisa gagal adalah cast antarmuka
  berversi pada runtime Evergreen terlalu tua (`Settings4`/`Profile3`/
  `Profile6`/`ICoreWebView2_13`/`ICoreWebView2_18`). Bila cast gagal,
  pengaturan itu tidak terpasang dan shell menampilkannya sebagai status,
  tidak mengklaimnya aktif. Tanpa `ICoreWebView2_18`, skema eksternal tetap
  tertahan handler `NavigationStarting` untuk navigasi tingkat atas.
- **Mode privat**: controller InPrivate WebView2 sungguhan; runtime terlalu
  tua → error jujur, tidak diam-diam jadi tab biasa. Tab privat tidak masuk
  berkas sesi.
- **Ompong Shield**: daftar bawaan `assets/filters/ompong-default.txt`
  didaftarkan sebagai filter `WebResourceRequested` per domain aturan
  (http/https × apex/subdomain, bukan `*`), keputusan akhir mesin filter
  core; blokir = respons 403 kosong, penghitung per tab di badge/panel.
  Menyalakan Shield setelah tab hidup mendaftarkan handler+filter ke
  controller yang sudah hidup saat itu juga, bukan hanya tab berikutnya;
  mematikannya cukup lewat saklar bersama yang dibaca handler. Iklan
  first-party/SSAI yang menyatu dengan stream tidak selalu terpisah.
- **Unduhan**: ditangani sendiri (folder pilihan/bawaan, nama aman +
  anti-tabrakan, progres, batal, buka folder). Ctrl+J.
- **Pengaturan**: wallpaper (3 varian), bilah bookmark, mesin pencari,
  Shield on/off, batas governor, folder unduhan, restore sesi — tersimpan
  di `%LOCALAPPDATA%\Ompong\settings.txt`, sesi di `session.txt`, data
  WebView2 di `WebView2\`. Restore sesi dimatikan = `session.txt` lama
  dihapus (saat dimatikan, saat mulai, dan saat simpan sesi). Menu Keluar
  melewati shutdown yang sama dengan tombol tutup jendela.
- Ikon ekstensi membuka Pengaturan → Ekstensi; host ekstensi CRX/MV3 belum
  terpasang di shell ini (dikerjakan terpisah) dan dinyatakan apa adanya.

## Bangun & uji

```powershell
cargo test --workspace                 # logika murni (semua OS)
cargo check -p ompong-windows --target x86_64-pc-windows-msvc
cargo build -p ompong-windows --release   # di Windows: target\release\ompong.exe
```

Syarat jalan: Windows 10/11 + Microsoft Edge WebView2 Evergreen Runtime.

## Status bukti (2026-12-23, dari Linux)

- `cargo test/clippy/fmt --workspace` lulus di Linux (stub + logika murni).
- `cargo check` lulus untuk `x86_64-pc-windows-gnu` dan
  `x86_64-pc-windows-msvc` (target ditambah via rustup).
- `cargo build --target x86_64-pc-windows-gnu` **gagal link** di VM Linux:
  `x86_64-w64-mingw32-dlltool` tidak ada. Belum ada `.exe` yang dihasilkan
  atau dijalankan; perilaku runtime (render, WebView2, InPrivate, Shield,
  unduhan, DPI, frame kustom) **belum terbukti** sampai diuji di Windows.
