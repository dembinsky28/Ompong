# Re-audit Seno — Paket Ompong Browser 0.1.0 sesudah perbaikan

Auditor: Seno Prasetyo, Divisi 04 Mutu dan Audit. Tanggal: 23 Desember 2026.
Audit awal: `docs/audit-seno-paket-0.1.0.md` (52/100, TAHAN).
Metode re-audit: pemeriksaan mekanis ulang oleh auditor sendiri —
`sha256sum -c` di `dist/`, folder Windows, dan folder Linux; bongkar
zip Windows + tar Linux + zip macOS dan `diff -r` terhadap folder sumber;
`file` pada semua artefak; pengamatan visual berdampingan
`design/mockups/v2-home.png` vs `dist/bukti/windows-wine-home.png`,
`dist/bukti/windows-wine-extensions.png`, dan
`platform/linux/app/evidence/linux-home.png`; membaca kode host ekstensi
Windows, server/token Linux, keamanan Android, dan fondasi Apple;
menjalankan ulang tes kunci (di bawah). Tidak ada kode diubah, tidak ada
push. Skill yang dipakai sebagai panduan: `ruflo_agents_skills_security_audit`
(katalog Ruflo dicek; runtime Ruflo tidak terpasang, jadi diterapkan
sebagai daftar periksa manual), `ponytail_ponytail_audit`,
`android_build_verification`. Kompleksitas: kompleks multi-OS.

Tes yang dijalankan ulang auditor dan hasilnya:

- `cargo test --workspace`: 57 core + 2 bin + 2 linux + **26 windows**
  lulus (dokumen bukti masih menulis 15 windows — basi, lihat temuan 11).
- E2E Linux dari tar hasil ekstrak (`python3 uji/e2e.py ./ompong`):
  **61/61 lulus**, memori 5 tab fixture terukur mesin 291 MB + shell
  3 MB = 295 MB.
- Unit test Android (`platform/android/app/run-tests.sh`): **36/36 lulus**.
- Checker Apple (`platform/apple-shared/check_apple_foundation.py`):
  semua lulus, 1 SKIP dinyatakan (`swiftc -parse`, toolchain tidak ada).
- `tools/validate.py`: OK.
- `aapt2 dump badging/permissions` APK: `id.sangdapa.ompong`, 0.1.0,
  minSdk 26, targetSdk 35, tepat 3 izin, ikon adaptive
  (`mipmap-anydpi-v26`). `zipalign -c` lulus. `apksigner` tidak bisa
  diulang auditor di sesi ini (`java: not found` di PATH); bukti
  `dist/bukti/apksigner-zipalign.txt` (v2+v3, CN=Ompong Debug) hash-nya
  cocok dengan APK saat ini.
- Probe token Linux terhadap biner paket yang berjalan (profil sementara):
  token ekstensi berbeda dari token sesi penuh; `POST /api/quit` dan
  `POST /api/tab/eval` dengan token ekstensi ditolak **403** — perbaikan
  scope L-1 bekerja. Tetapi probe yang sama membuktikan temuan 1 di bawah.

## Vonis

**Syarat Bos "lolos audit bagus 100%" TIDAK terpenuhi. Jauh dari itu.**
Skor keseluruhan naik dari 52 menjadi **59/100** karena perbaikan nyata
(visual v2 Windows/Linux, host ekstensi Windows tertulis, keamanan
Android diperketat, label placeholder macOS, README payung + hash semua
artefak). Tetapi tiga hal menahan vonis:

1. Ada celah keamanan Critical baru-terbukti di jalur ekstensi Linux
   (temuan 1) — halaman web yang cocok match pattern ekstensi dapat
   membaca berkas lokal di luar folder ekstensi.
2. Windows dan Android tetap nol bukti runtime: WebView2 belum pernah
   memuat satu halaman pun, APK belum pernah jalan di perangkat/emulator
   mana pun. Bos tetap penguji runtime pertama untuk keduanya — boleh
   hanya bila dinyatakan terang sebagai pembuktian pertama, bukan
   sebagai "sudah lolos audit".
3. macOS/iOS belum dikompilasi sama sekali; tidak ada aplikasi Apple
   yang bisa diuji siapa pun.

Yang boleh diserahkan sekarang, dengan label jujur per OS seperti di
`dist/README-uji.txt` (labelnya sudah benar): Linux untuk uji browsing
**tanpa memasang ekstensi** sampai temuan 1–2 diperbaiki; Windows dan
Android sebagai uji runtime pertama yang dinyatakan terang; macOS/iOS
jangan diserahkan sebagai aplikasi.

## Skor per OS

Bobot keseluruhan: Linux 25%, Windows 25%, Android 20%, macOS 15%,
iOS 15% (OS yang bisa diuji Bos berbobot lebih besar).

| OS | Awal | Re-audit | Terbukti | Sebagian | Belum terbukti |
|---|---|---|---|---|---|
| Linux | 72 | **76/100** | Hash+isi tar identik folder; E2E paket 61/61 diulang auditor; beranda kini menempel mockup v2; token ekstensi ber-scope (quit/eval 403 terprobe); install.sh Exec/Icon absolut; HTTPS nyata example.com (klaim bukti, tidak diulang auditor) | Ekstensi subset fixture http 127.0.0.1; Shield fixture | **Keamanan ekstensi (temuan 1–2)**; situs https nyata luas (Wikipedia timeout), YouTube/Spotify, ekstensi di https, benchmark RAM vs Madify/Brave, jendela native |
| Windows | 48 | **62/100** | PE32+ GUI x86-64, metadata FileVersion 0.1.0 tertanam, zip identik folder + LICENSE kini ikut, beranda Wine menempel mockup v2, halaman ekstensi tampil di Wine, host ekstensi nyata di kode (`AddBrowserExtension`/`GetBrowserExtensions`/Remove/Enable, dialog izin semua izin manifest, ekstraksi CRX anti-traversal) + 26 unit test lulus, README uji kini jujur | Shell native jalan di Wine (bukan Windows) | **Runtime WebView2 apa pun**: navigasi, Shield, unduhan, privat, dan `AddBrowserExtension` belum pernah berhasil dieksekusi sekali pun; SmartScreen; ikon/popup/badge ekstensi di toolbar belum ada; pasang langsung Chrome Web Store belum bisa |
| Android | 58 | **66/100** | APK 82.941 B hash cocok, aapt2 diulang auditor, adaptive icon, unit test 36/36 diulang, cleartext mati kecuali localhost/127.0.0.1, `MIXED_CONTENT_NEVER_ALLOW`, SSL `handler.cancel()` tanpa opsi lanjut, cookie pihak ketiga mati di privat + pembersihan cookie sesi/host saat privat terakhir tutup, izin minimal, allowBackup=false | Kode WebView lengkap di atas kertas | **Runtime apa pun** (emulator tanpa KVM, belum ada screenshot); isolasi privat penuh (temuan 4); ekstensi Chrome memang tidak bisa di WebView |
| macOS | 30 | **38/100** | Nama zip kini `…-macos-placeholder.zip` (M-1 beres), struktur .app + placeholder berlabel jujur (skrip sh 299 byte exit 1, terverifikasi auditor), `project.yml` XcodeGen, checker diperkuat lulus diulang auditor, aturan Shield 264 sama hasil konversi | Kode Swift WKWebView 995 baris + subset ekstensi content-script 103 baris, belum dikompilasi | Kompilasi, runtime, codesign/notarization — wajib Mac; subset ekstensi punya bug pola host (temuan 9) |
| iOS | 28 | **34/100** | Kode SwiftUI/WKWebView 621 baris + Safari Web Extension subset MV2 (activeTab+storage), `project.yml` dua target, checker struktur lulus | — | Tidak ada artefak di `dist/`; belum dikompilasi; entitlement `com.apple.developer.web-browser` belum diberikan Apple |
| **Keseluruhan** | 52 | **59/100** | | | |

## Perbaikan audit awal yang terverifikasi beres

- **L-1 (sebagian besar)**: token sesi penuh tidak lagi masuk shim.
  Token ekstensi terpisah dan ber-scope hanya `/api/ext/api` + `/ext/`
  (`crates/ompong-linux/src/server.rs:160-166`); probe auditor:
  quit/eval dengan token ekstensi = 403. Sisa celahnya temuan 1–2.
- **W-1**: README Windows tidak lagi menyuruh menguji yang tidak ada;
  host ekstensi kini benar-benar tertulis dan daftar uji + status bukti
  jujur ("AddBrowserExtension belum pernah berhasil dieksekusi").
- **P-1**: `dist/README-uji.txt` payung dengan status per OS ada;
  `dist/SHA256SUMS` memuat keempat artefak + kedua README, semua OK
  saat `sha256sum -c` auditor. Hash artefak cocok dengan
  `docs/bukti-fungsi.md`: windows `cfae438c…`, linux `76911fcb…`,
  android `21d8e342…`, macos `c00d4551…`.
- **W-2/L-2 visual**: beranda Windows (Wine) dan Linux kini menempel
  mockup v2 — bulan bercelah bercahaya, palem, perahu, pantulan,
  placeholder pencarian, tombol cari gradien, tile berlabel. Sisa
  selisih kecil di temuan 8.
- **L-3 launcher**: `install.sh` menulis Exec/Icon absolut (termasuk
  kutip path ber-spasi); template `.desktop` dinyatakan sebagai template.
- **A-1**: cleartext global mati, mixed content ditolak, SSL tanpa
  "tetap lanjut" — ketiganya terverifikasi di kode + manifest APK.
- **M-1**: zip macOS diganti nama placeholder; **I-1**: iOS dinyatakan
  tidak ada artefak di README payung; LICENSE masuk zip Windows.

## Temuan tersisa, urut paling fatal

### 1. Critical — Linux: halaman web dapat membaca berkas lokal di luar folder ekstensi
`serve_ext_file` (`crates/ompong-linux/src/server.rs:253-300`) hanya
menolak `file.contains("..")`, lalu `ext_dir(...).join(file)`. Bila
`file` absolut (path `/ext/<id>//etc/hostname`), `Path::join` membuang
prefix folder ekstensi. Probe auditor terhadap biner paket: permintaan
itu dengan token ekstensi menjawab **200** (isi berkas kosong di VM ini,
tetapi rutenya lolos; varian `..` ter-encode ditolak 403). Token
ekstensi + id ekstensi + port semuanya ada di shim yang disuntikkan ke
dunia utama halaman (isolated world belum ada, diakui README), dan
server menjawab `Access-Control-Allow-Origin: *`. Jadi situs mana pun
yang cocok match pattern satu ekstensi terpasang dapat mencuri token
lalu membaca berkas apa pun yang terbaca pengguna (profil browser,
kunci SSH, dokumen) dan membacanya lintas origin. Ini membatalkan
klaim keamanan paket Linux selama ekstensi terpasang.
Perbaikan: tolak komponen kosong/absolut, kanonikalisasi hasil join dan
wajibkan `starts_with(ext_dir_kanonis)`, tambah tes regresi untuk
`//etc/passwd`, `a/../../`, dan symlink; idealnya token per ekstensi
(temuan 2) + isolated world.

### 2. Important — Linux: satu token ekstensi bersama = impersonasi semua ekstensi
Token ekstensi tunggal dipakai semua ekstensi dan `/api/ext/api`
percaya `extId` dari body (`crates/ompong-linux/src/app.rs:715-813`).
Halaman yang mencuri token dapat membaca/menulis/menghapus
`storage.local` ekstensi lain, memalsukan `runtime.sendMessage`, dan
memanggil `tabs.query` (URL+judul tab aktif bocor ke halaman). Scope
terhadap API shell sudah benar; scope antar-ekstensi belum ada.
Perbaikan: token per ekstensi yang terikat `extId` di server, bukan
dipercaya dari body.

### 3. Important — Windows: nol bukti runtime mesin; Bos penguji pertama
Satu-satunya bukti visual sendiri menulis "Mesin belum jalan" dan
halaman ekstensi menampilkan toast `CreateCoreWebView2Environment
gagal: File not found. (0x80070002)`. Kode host ekstensi rapi di atas
kertas — dialog izin mencakup izin opsional/tidak dikenal/host/
content-script urut risiko, ekstraksi CRX menolak traversal berlapis,
runtime tua dinyatakan — tetapi tidak satu pun jalur WebView2 pernah
berhasil dieksekusi. Skor Windows tidak bisa naik jauh sebelum ada
bukti di Windows asli: navigasi situs nyata, Shield memblokir,
`AddBrowserExtension` benar memasang dan ekstensi benar berjalan di
halaman, unduhan, privat. Label di README sudah jujur; jangan naikkan
labelnya sebelum bukti itu ada.

### 4. Important — Android: nol bukti runtime; privat belum privat penuh
APK belum pernah jalan di mana pun (emulator gagal KVM, log jujur).
Di atas kertas keamanan membaik nyata, tetapi: (a) cookie berbagi
selama tab privat terbuka (diakui jujur di README); (b) yang belum
diakui: `setDomStorageEnabled(true)` tanpa pemisahan/pembersihan
WebStorage — localStorage/IndexedDB dari tab privat berbagi dengan tab
biasa dan menetap sesudah privat ditutup (`clearCache` tidak
menghapusnya). Klaim "sesi privat bersih" di daftar uji hanya benar
untuk cookie. Perbaikan arah: AndroidX WebKit multi-profile, atau
minimal nyatakan batas DOM storage di README dan bersihkan
`WebStorage` saat privat terakhir tutup (dengan konsekuensi ikut
mengeluarkan data situs sama di tab biasa, seperti cookie).

### 5. Important — macOS/iOS: belum ada aplikasi, hanya fondasi
Zip macOS adalah placeholder berlabel (sudah jujur), iOS tidak ada
artefak. Checker Apple yang diperkuat memang memeriksa plist/JSON/
project.yml/aturan Shield/isi zip, tetapi `swiftc -parse` SKIP dan
tidak ada typecheck — lulus checker bukan bukti Swift terkompilasi.
Entitlement browser bawaan iOS butuh persetujuan Apple; tanpa itu
signing perangkat/TestFlight gagal (sudah dicatat di project.yml).
Keduanya tidak boleh dihitung sebagai "OS siap uji" dalam klaim apa pun.

### 6. Important — Linux belum browser mandiri dan klaim ringan belum terukur
Paket 461 KB wajib Chromium/Chrome/Brave terpasang; UI shell dibuka di
browser lain dan konten tab adalah screencast CDP. E2E auditor sendiri
mengukur 295 MB untuk 5 tab fixture — belum ada benchmark melawan
Madify/Brave/Edge, jadi "lebih ringan dan kencang dari Madify" belum
terbukti di OS mana pun. Uji https nyata baru example.com lulus;
Wikipedia timeout 60 detik di VM; YouTube/Spotify dan ekstensi di
halaman https (fetch shim ke `http://127.0.0.1` dari origin https rawan
mixed-content/Private Network Access) belum terbukti.

### 7. Minor — Windows: pengalaman ekstensi belum setara Chrome
Ikon/popup/badge ekstensi di toolbar belum ditampilkan shell dan
pasang langsung dari halaman Chrome Web Store belum bisa (unduh .crx
manual) — keduanya dinyatakan jujur di README. Daftar ekstensi di
pengaturan hanya menampilkan 6 baris pertama + baris ringkasan.
Untuk syarat Bos "ekstensi lengkap seperti Chrome", ini belum sampai.

### 8. Minor — Visual: dekat mockup, belum identik
Windows: celah bulan di kanan-bawah (mockup kanan-atas), bukit
membulat (mockup poligon), palem lebih rimbun dari mockup, ikon
bookmark/shortcut beda gaya, tanpa badge angka Shield/ekstensi, pill
"Mesin belum jalan" menggantikan pill memori, ikon kaca pembesar
address bar miring aneh. Halaman ekstensi: gradasi header ber-pita
vertikal terlihat, toast error menutupi kaki halaman, tombol baris
berlabel "Ubah ›" untuk aksi pasang (menyesatkan). Linux paling dekat:
selisihnya tanda baca "Selamat pagi , Rabu" (spasi sebelum koma),
pill 117 MB vs 312 MB mockup (itu angka nyata, wajar), tanpa badge
ekstensi. Cukup layak uji visual; belum layak diklaim persis Madify.

### 9. Minor — macOS subset ekstensi: pola host bocor dan path tak divalidasi
`Extensions.swift:76-84` memakai `location.hostname.endsWith(host)`
tanpa batas titik: pola `*://*.youtube.com/*` juga cocok untuk
`notyoutube.com`/`evil-youtube.com`, dan skema/path pola diabaikan.
`jsPath` dari manifest di-`appendingPathComponent` tanpa menolak `../`
sehingga manifest dapat menunjuk berkas di luar folder ekstensi untuk
disuntikkan ke halaman. `supportedPermissions` mencantumkan
storage/scripting/tabs/contextMenus padahal tidak ada chrome.* API yang
disediakan — daftar "tidak didukung" jadi terlalu optimistis. Belum
berdampak (belum dikompilasi), perbaiki sebelum build Mac pertama.

### 10. Minor — Android: inkonsistensi kecil dan tanda tangan debug
`Urls.isLocalHost` mengizinkan seluruh 127.0.0.0/8 tetapi network
security config hanya 127.0.0.1 + localhost/*.localhost — http ke
127.0.0.2 akan lolos normalisasi lalu diblokir config. `file://` yang
diketik pengguna diteruskan dan `setAllowFileAccess`/
`setAllowContentAccess` tidak diatur eksplisit (bergantung bawaan
WebView). APK bertanda kunci debug "CN=Ompong Debug" dan exe Windows
unsigned — diakui jujur, cukup untuk uji, jangan distribusi publik,
belum ada jalur update tepercaya di keduanya.

### 11. Minor — Dokumen masih basi di tiga tempat
`docs/bukti-fungsi.md` menulis regresi "15 windows" (aktual 26) dan
paragraf penutupnya masih berkata README Windows dikoreksi menjadi
"ekstensi belum ada", padahal host ekstensi kini terpasang.
`README.md` repo masih memuat tabel aspirasional CEF Linux/macOS +
"Manifest V3 from the Chrome Web Store" untuk Windows dan kalimat
"There is no installable native browser yet" yang bertabrakan dengan
status paket uji di baris yang sama. `dist/README-uji.txt` berkata
"audit ulang Seno menyusul" — sesudah laporan ini terbit kalimat itu
basi. Perbarui ketiganya agar tidak ada klaim yang saling menabrak.

## Yang mustahil dibuktikan di VM ini

- **Windows asli**: runtime WebView2 Evergreen, navigasi/Shield/
  ekstensi/unduhan/privat jalan, SmartScreen, RAM di Task Manager.
  Wine 9 + Fixed Runtime resmi sudah dicoba dan gagal 0x80000003;
  mengulang di Wine tidak akan membuktikan apa-apa lagi.
- **Android perangkat**: emulator butuh KVM yang tidak ada; runtime,
  screenshot, perilaku WebView Tecno Spark 10 Pro Bos hanya bisa di HP
  Bos (atau lab perangkat).
- **Apple**: kompilasi Swift/Xcode, simulator, codesign, notarization,
  persetujuan entitlement browser iOS, App Store — wajib Mac + akun
  Apple. Di VM hanya struktur yang bisa diperiksa.
- **Benchmark adil vs Madify** di perangkat Bos dan pemblokiran iklan
  first-party YouTube/Spotify di situs asli dengan akun Bos: butuh
  perangkat/jaringan Bos; di VM paling jauh fixture dan situs publik
  tanpa login.

Yang **bukan** mustahil, hanya belum dikerjakan: perbaikan temuan 1–2
+ tes regresinya, uji https nyata Linux lebih luas, benchmark fixture
tab banyak, dan pembaruan dokumen temuan 11. Itu semua bisa dan harus
selesai di VM sebelum paket berikutnya disebut lolos audit.

## Syarat gerbang berikutnya

1. Perbaiki temuan 1–2 (traversal `/ext/` + token per ekstensi) dengan
   tes regresi yang gagal di build sekarang dan lulus sesudahnya.
2. Bukti runtime Windows asli dan Android HP Bos, dinyatakan sebagai
   pembuktian pertama, untuk navigasi + Shield + ekstensi (Windows) /
   beranda + navigasi + Shield + privat (Android).
3. Kompilasi macOS/iOS di Mac atau keluarkan keduanya dari hitungan
   "semua OS" sampai ada biner.
4. Benchmark RAM tab banyak vs pembanding dan matriks situs nyata
   (termasuk YouTube/Spotify) sebelum klaim ringan/Shield dinaikkan.
5. Samakan dokumen (temuan 11) dengan keadaan paket.
