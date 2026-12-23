# Audit Seno — Paket Ompong Browser 0.1.0 (semua OS)

Auditor: Seno Prasetyo, Divisi 04 Mutu dan Audit. Tanggal: 23 Desember 2026.
Metode: pemeriksaan mekanis ulang oleh auditor (unzip -l, sha256sum -c,
objdump/readelf/ldd, aapt2 dump badging, menjalankan ulang E2E Linux dari
paket tar, unit test Android, checker Apple), membaca kode terkait, dan
pengamatan visual bukti vs `design/mockups/v2-home.png`. Tidak ada kode
diubah, tidak ada push.

## Vonis

**TAHAN sebagai paket "semua OS siap uji Bos".** Bos bukan penguji pertama,
dan pada 3 dari 5 OS Bos memang akan jadi penguji runtime pertama. Yang
boleh diserahkan sekarang, dengan label jujur per OS:

- **Linux**: uji terbatas boleh setelah temuan Critical L-1 diperbaiki
  (atau dengan larangan memasang ekstensi `<all_urls>`/situs tak tepercaya
  selama uji). Fungsinya paling terbukti.
- **Android**: uji perangkat Bos boleh sebagai *pembuktian runtime pertama
  yang dinyatakan terang-terangan* (emulator terbukti tidak bisa jalan di
  VM), bukan sebagai build yang sudah lolos gerbang runtime.
- **Windows**: hanya uji visual shell/beranda. Browsing WebView2 dan
  ekstensi belum terbukti sama sekali; daftar uji di README harus
  dikoreksi dulu (temuan W-1).
- **macOS/iOS**: tidak ada yang bisa diuji Bos. Placeholder dan kode
  sumber saja; jangan masukkan ke paket uji seolah aplikasi.

## Skor per OS

| OS | Skor | Terbukti | Sebagian | Belum terbukti |
|---|---|---|---|---|
| Linux | 72/100 | E2E paket 54/54 lulus diulang auditor; hash paket cocok; Shield fixture (ads/trackers/social + kosmetik), tab privat tak masuk riwayat, unduhan, ekstensi unpacked subset, persistensi restart | Visual jauh dari mockup; mesin eksternal wajib; ekstensi hanya fixture http 127.0.0.1 | Situs nyata https, YouTube/Spotify, RAM tab banyak, ekstensi di https (fetch ke http://127.0.0.1 dari halaman https rawan mixed-content/PNA) |
| Windows | 48/100 | PE32+ x86-64 GUI asli, ikon+metadata versi 0.1.0 tertanam (.rsrc, string UTF-16 FileVersion/ProductName terverifikasi), WebView2Loader.dll x64 ikut, hash zip=hash folder, README jujur soal unsigned/SmartScreen | Beranda native di Wine mendekati mockup | Mesin WebView2 jalan (bukti Wine sendiri menulis "Mesin belum jalan"), navigasi, Shield situs nyata, unduhan, privat, ekstensi (host belum terpasang di kode) |
| Android | 58/100 | APK asli 73 KB, aapt2 ulang auditor cocok (id.sangdapa.ompong, 0.1.0, min26/target35, 3 izin), apksigner v2+v3, zipalign, unit test 31/31 diulang auditor, hash filter APK=sumber | Kode WebView lengkap di atas kertas (1382 baris MainActivity) | Runtime apa pun: emulator gagal KVM (log jujur), belum ada screenshot; HP Bos = runtime pertama |
| macOS | 30/100 | Struktur .app, Info.plist valid, ikon .icns, aturan Shield 264, placeholder berlabel jujur, checker Apple lulus diulang auditor | Kode Swift WKWebView ~995 baris belum dikompilasi | Kompilasi, runtime, notarization — executable zip adalah skrip sh 299 byte yang exit 1 |
| iOS | 28/100 | Kode SwiftUI/WKWebView + Safari Web Extension subset (manifest MV2, activeTab+storage), checker struktur lulus | — | Tidak ada artefak di dist/ sama sekali; belum dikompilasi, entitlement browser bawaan belum diberikan Apple |
| **Keseluruhan** | **52/100** | | | |

## Temuan Critical

### L-1 (Linux, keamanan) Token sesi shell bocor ke halaman web lewat shim ekstensi
`crates/ompong-linux/src/ext.rs:174-185` menyematkan token sesi asli ke
dalam `shim_js` sebagai header `X-Ompong-Token`, lalu
`bootstrap_js` (ext.rs:285) menyuntikkannya ke content script di dunia
utama halaman (README sendiri mengakui isolated world belum ada), dan
`window.chrome` hasil shim bisa dipanggil skrip halaman. Halaman yang
cocok dengan match pattern ekstensi dapat membungkus `fetch` sebelum
content script `document_idle` jalan, mencuri token, lalu memanggil API
shell apa pun dari origin mana pun karena server menjawab
`Access-Control-Allow-Origin: *` (`server.rs:113`) — termasuk
`POST /api/tab/eval` (evaluasi JS arbitrer di tab, `server.rs:488`) dan
`/api/quit`. Ini membatalkan klaim "token sesi" di README-uji Linux.
Perbaikan arah: token tidak boleh masuk konteks halaman; pisahkan token
API ekstensi ber-scope sempit per ekstensi, atau jalankan content script
di isolated world (CDP `Page.addScriptToEvaluateOnNewDocument` dengan
world terpisah / `Runtime.evaluate` contextId), dan hapus
`/api/tab/eval` dari build paket.

### W-1 (Windows, kejujuran klaim) README uji menyuruh Bos menguji ekstensi Chrome Web Store yang belum ada
`dist/windows-x64/README-uji.txt` butir 6: "pasang ekstensi Manifest V3
dari Chrome Web Store, ikon, popup, badge…". Kode sendiri berkata
sebaliknya: `crates/ompong-windows/src/platform/mod.rs:700-702`
`ExtensionsInfo => status "Host ekstensi belum terpasang di shell ini"`,
dan tidak ada pemanggilan API ekstensi WebView2 di seluruh crate.
Bos akan menghabiskan waktu menguji fungsi yang mustahil dan menemukan
sendiri kegagalannya — persis pola yang dilarang SOP. Koreksi README:
ekstensi = belum ada; yang diuji hanya shell + (bila mesin jalan)
navigasi/Shield/unduhan.

### P-1 (Paket, gerbang mutu) Tiga OS menyerahkan Bos sebagai penguji runtime pertama
Windows: satu-satunya bukti `dist/bukti/windows-wine-home.png` menunjukkan
pill **"Mesin belum jalan"** — WebView2 tidak pernah terbukti memuat satu
halaman pun. Android: `dist/bukti/emulator.log` membuktikan emulator
gagal (KVM), tidak ada screenshot runtime. macOS/iOS: belum dikompilasi.
Paket bernama "0.1.0 semua OS" tanpa label status per OS di permukaan
(dist/ tidak punya README payung; `dist/README-uji.txt` ternyata hanya
Android, `dist/SHA256SUMS` hanya memuat APK+README itu) membuat kesan
kelima OS setara. Tambahkan README payung dist/ dengan tabel status
terbukti/sebagian/belum per OS dan hash keempat artefak
(win `6e3918aa…`, linux `f5e590d3…`, macos `a992f3a8…`, android
`e383a3f0…` — hash auditor hitung sendiri; saat ini zip/tar tidak punya
hash resmi di mana pun).

## Temuan Important

- **W-2 Visual Windows vs mockup**: tata letak dekat, tetapi detail
  AI-Slop masih terlihat di `windows-wine-home.png`: bulan jadi huruf "C"
  polos tanpa glow/pusat cahaya mockup; gradasi langit ber-pita (banding)
  kasar; palem dan perahu mockup hilang, bukit jadi poligon tajam; kotak
  pencarian tengah tanpa placeholder "Cari di web atau ketik alamat" dan
  tombol kanan berupa cincin kosong bukan ikon cari gradien; ikon
  Shield/ekstensi di toolbar mungil dan tak terbaca; tile shortcut huruf
  polos. Layak sebagai fondasi, belum layak diklaim "seperti Madify".
- **L-2 Visual Linux jauh dari mockup**: `platform/linux/app/evidence/linux-home.png`
  beranda polos gelap tanpa wallpaper matahari terbenam sama sekali,
  tanpa tanggal, sapaan beda ("Selamat pagi, Bos"), hanya 1 shortcut
  fixture, teks debug di kaki ("Ompong Shield aktif · 236 aturan… Memori
  144 MB (mesin 140 MB + shell 3,7 MB)") yang tidak ada di mockup, label
  "Ompong" + "1 tab" di chrome yang tidak ada di mockup. Panel Shield
  (`linux-web-shield.png`) dan halaman ekstensi (`linux-extensions.png`)
  justru rapi dan jujur. Beranda Linux harus disamakan ke mockup sebelum
  Bos menilai tampilan.
- **L-3 Bukan browser mandiri**: paket Linux 440 KB tidak membundel mesin;
  wajib chromium/chrome/brave terpasang, UI shell dibuka di browser lain
  dan konten tab adalah screencast CDP yang klik/ketiknya diteruskan
  (`crates/ompong-linux/src/app.rs` refresh_screencast). README jujur soal
  ini — bagus — tetapi klaim "ringan/kencang" belum terukur: bukti sendiri
  142–144 MB untuk 1 tab fixture, E2E auditor 294 MB untuk 5 tab fixture
  (mesin 291 MB). Belum ada benchmark vs Madify/Brave. `ompong.desktop`
  juga rusak untuk hasil ekstrak: `Exec=ompong` mengandaikan PATH dan
  `Icon=ompong-icon-256` tidak terpasang di tema ikon.
- **A-1 Keamanan Android melemahkan klaim privasi**: manifest
  `usesCleartextTraffic="true"`, `MIXED_CONTENT_COMPATIBILITY_MODE`
  (MainActivity.java:525), dan dialog SSL memberi tombol "Tetap lanjut"
  (handler.proceed, :698-711). Untuk browser yang menjual Shield/privasi,
  cleartext global + mixed content kompatibilitas harus dibenarkan atau
  diperketat; minimal catat di README uji. Cookie tab privat berbagi
  penyimpanan dengan tab biasa sudah diakui jujur di README — tetap
  batas privasi nyata, bukan privat penuh.
- **A-2/W-3 Tanda tangan**: APK kunci debug "CN=Ompong Debug" dan exe
  Windows unsigned — keduanya diakui jujur. Konsekuensi yang belum
  ditulis untuk Windows: tidak ada jalur update tepercaya; untuk Android
  sudah ditulis (hapus dulu bila kunci berganti). Cukup untuk uji, jangan
  distribusi publik.
- **M-1 macOS zip menyesatkan di permukaan**: nama
  `Ompong-0.1.0-macos.app.zip` tampak seperti aplikasi; isinya placeholder
  (README di dalam zip jujur, tetapi Bos harus membongkar dulu untuk
  tahu). Ganti nama/label, mis. `…-macos-placeholder.zip`, atau keluarkan
  dari paket uji.
- **I-1 iOS tidak ada di dist/**: paket "semua OS" hanya memuat 4 artefak;
  iOS hanya kode sumber + `platform/ios/README-uji.md`. Nyatakan di README
  payung (P-1) atau jangan klaim lima OS.
- **D-1 README repo basi**: `README.md` masih "phase 2 … not an installable
  browser yet" dan tabel OS menjanjikan CEF Linux/macOS + ekstensi Chrome
  Web Store Windows, padahal paket Linux bukan CEF dan host ekstensi
  Windows belum ada. Perbarui status agar tidak bertabrakan dengan dist/.

## Temuan Minor

- Hash internal semua cocok: `sha256sum -c` lulus di dist/ (APK),
  dist/windows-x64/, dan paket Linux (14 berkas); isi zip Windows sama
  persis dengan folder windows-x64. Yang kurang hanya hash artefak
  zip/tar di permukaan (P-1) dan LICENSE di zip Windows (Linux punya).
- Ikon: Windows .ico 5 ukuran tertanam; Linux PNG 256; Android satu PNG
  nodpi (bisa burik di sebagian launcher, belum ada adaptive icon);
  macOS .icns 168 KB; iOS ikon 1024. Konsisten identitas cincin Ompong.
- Linux: token 16 byte dari /dev/urandom (cukup), bind hanya 127.0.0.1,
  CDP lewat pipe bukan port debug terbuka, `--no-sandbox` hanya opt-in —
  tiga hal ini benar dan patut dipertahankan. Fallback token dari waktu
  bila /dev/urandom gagal sebaiknya gagal tertutup, bukan token lemah.
- Android: izin minimal (INTERNET, ACCESS_NETWORK_STATE,
  POST_NOTIFICATIONS), allowBackup=false, Safe Browsing aktif, izin
  kamera/mikrofon web ditolak — bagus. Unduhan meneruskan cookie ke
  DownloadManager (perlu, tetapi catat: cookie keluar dari WebView).
- Checker Apple (`check_apple_foundation.py`) hanya memeriksa kurung
  seimbang + penanda string + plist/JSON; lulusnya bukan bukti Swift
  terkompilasi. Jangan kutip sebagai bukti fungsi.
- Filter Shield 236 jaringan/28 kosmetik/2 scriptlet diabaikan konsisten
  di semua OS dan dinyatakan bukan EasyList; iklan first-party
  YouTube/Spotify tidak dijanjikan hilang di semua README. Kejujuran ini
  sudah benar — yang belum ada adalah matriks uji situs nyata di OS mana
  pun.

## Yang sudah benar (pertahankan)

Kejujuran batas per OS di README masing-masing paket (Linux bukan CEF,
Android ekstensi Chrome tidak bisa, macOS placeholder, iOS subset Safari,
Shield bukan EasyList) adalah standar yang benar. E2E Linux 54/54 dan
unit test Android 31/31 benar-benar lulus saat diulang auditor dari
artefak paket, bukan hanya klaim. Hash internal rapi.

## Syarat lolos gerbang berikutnya

1. Perbaiki L-1 (token) dan W-1 (README Windows); tambah README payung
   dist/ + hash semua artefak (P-1).
2. Windows: bukti WebView2 memuat situs nyata + Shield memblokir di
   Windows asli/Wine dengan runtime, atau label eksplisit "uji shell
   saja".
3. Android: screenshot runtime pertama (HP Bos bila memang itu jalurnya,
   dinyatakan sebagai pembuktian pertama) untuk beranda, navigasi, Shield.
4. Linux: beranda disamakan ke mockup v2; uji situs https nyata termasuk
   ekstensi di https; benchmark RAM jujur vs pembanding.
5. macOS/iOS: kompilasi di Mac + bukti jalan, atau keluarkan dari paket
   uji Bos sampai ada.
