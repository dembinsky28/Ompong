# ompong-windows — shell Windows Ompong Browser

Aplikasi Rust native Windows orisinal: Win32 custom-frame + GDI untuk
chrome-nya, WebView2 Evergreen sebagai mesin web. Tampilan gelap mengikuti
`design/mockups/v2.html`: tab pill, address bar pill gradien, bookmark bar,
memory pill, ikon Shield + ekstensi, beranda wallpaper/jam/search/shortcut.

## Arsitektur

- `src/model.rs`, `src/layout.rs`, `src/theme.rs`, `src/scene.rs`,
  `src/extensions.rs` — logika murni (`forbid(unsafe_code)`), teruji di
  Linux: tab/sesi lazy, resolusi URL-vs-pencarian + kebijakan core,
  pengaturan, unduhan, geometri/hit-test, palet, renderer wallpaper
  beranda (gradasi ber-dither, bulan bercelah+glow, palem/perahu/
  pantulan), dan rencana pasang ekstensi (validator manifest/CRX core,
  teks dialog izin, transisi daftar terpasang).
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
- **Host ekstensi WebView2** (`ICoreWebView2Profile7`, tersedia di
  webview2-com 0.39 — tidak perlu FFI manual): environment dibuat dengan
  `AreBrowserExtensionsEnabled=true`; Pengaturan → Ekstensi memasang
  berkas `.crx` (tanda tangan CRX3 + ZIP + manifest diverifikasi
  `ompong-core`, diekstrak aman ke `%LOCALAPPDATA%\Ompong\extensions\`)
  atau folder unpacked, selalu sesudah dialog izin yang menampilkan
  semua izin manifest (termasuk opsional/tidak dikenal, urut risiko,
  bawaan tombol "Tidak"). Daftar ekstensi profil dimuat dengan
  `GetBrowserExtensions`; saklar = `Enable`, tombol Hapus = `Remove`
  dengan konfirmasi. Profil yang dipakai profil default (bukan
  InPrivate); bila belum ada tab web biasa, controller tersembunyi
  pemilik profil dibuat hanya atas permintaan UI ekstensi agar lazy
  start beranda utuh. Runtime terlalu tua untuk Profile7 dinyatakan
  apa adanya. Batas jujur: pasang langsung dari halaman Chrome Web
  Store belum bisa (unduh `.crx` dulu), ikon/popup/badge ekstensi di
  toolbar belum ditampilkan shell, dan `AddBrowserExtension` belum
  pernah berhasil dieksekusi di lingkungan uji kami (lihat Status
  bukti) — belum terbukti runtime sampai Windows asli.
- Argumen baris perintah pertama (URL/path berkas/`ompong://ekstensi`)
  dibuka saat mulai; kegagalan mesin/ekstensi dicatat ke
  `%LOCALAPPDATA%\Ompong\ompong.log`.

## Bangun & uji

```powershell
cargo test --workspace                 # logika murni (semua OS)
cargo check -p ompong-windows --target x86_64-pc-windows-msvc
cargo build -p ompong-windows --release   # di Windows: target\release\ompong.exe
```

Syarat jalan: Windows 10/11 + Microsoft Edge WebView2 Evergreen Runtime.

## Status bukti (2026-12-23, dari Linux + Wine 9)

- `cargo test -p ompong-windows -p ompong-core` lulus di Linux
  (windows 26, core 57+2); `cargo clippy --all-targets` bersih di Linux
  dan target `x86_64-pc-windows-gnu`; `cargo fmt` bersih.
- Build release `x86_64-pc-windows-gnu` (mingw) menghasilkan PE32+ GUI
  x86-64; DLL hanya sistem + `WebView2Loader.dll`. Paket uji di
  `dist/windows-x64/` (exe + loader + README-uji + LICENSE + SHA256SUMS).
- Beranda native terbukti tampil di Wine 9 + Xvfb:
  `dist/bukti/windows-wine-home.png` (bulan bercelah+glow, gradasi tanpa
  pita, palem/perahu/pantulan, placeholder search, tombol cari gradien,
  ikon Shield/puzzle, tile berlogo) dan UI Ekstensi di
  `dist/bukti/windows-wine-extensions.png`. Wine bukan Windows asli;
  font pengganti.
- Mesin WebView2 **belum terbukti memuat halaman** di lingkungan ini,
  dengan bukti persis: tanpa runtime `CreateCoreWebView2Environment`
  gagal `0x80070002`; installer resmi (bootstrapper maupun standalone
  x64) adalah stub 32-bit dan Wine VM ini tanpa wine32
  (`syswow64\ntdll.dll error c0000135`); Fixed Version Runtime
  144.0.3719.93 x64 yang diekstrak manual dan ditunjuk lewat
  `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` gagal `0x80000003`, juga dengan
  `--no-sandbox --disable-gpu` (`dist/bukti/windows-wine-webview2-gagal.png`).
  Jadi navigasi/Shield situs nyata/unduhan/privat/ekstensi **belum
  terbukti runtime** sampai diuji di Windows asli.
