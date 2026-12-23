# Re-audit 2 Seno — Paket Ompong Browser 0.1.0 sesudah perbaikan dari 59/100

Auditor: Seno Prasetyo, Divisi 04 Mutu dan Audit. Tanggal: 23 Desember 2026.
Audit sebelumnya: `docs/audit-seno-paket-0.1.0.md` (52/100, TAHAN),
`docs/audit-seno-paket-0.1.0-reaudit.md` (59/100).
Metode: pemeriksaan mekanis dan probe serangan oleh auditor sendiri —
membaca kode isolated world Linux (`ext.rs`, `app.rs`, `server.rs`),
menjalankan probe dua ekstensi (penyerang + korban) terhadap biner paket,
membaca dan menghitung ulang data mentah benchmark + Shield situs nyata,
`sha256sum -c` di `dist/` dan subfoldernya, membongkar tar Linux + zip
Windows + zip macOS dan `diff -r` terhadap folder sumber, me-render
sendiri scene wallpaper Windows dari kode murni `scene.rs`/`theme.rs`
lalu membandingkannya berdampingan dengan `design/mockups/v2-home.png`,
membaca kode Android `WebStorage` dan memeriksa `classes.dex` APK,
serta menjalankan ulang tes kunci (di bawah). Tidak ada kode diubah,
tidak ada push. Skill panduan: `ruflo_agents_skills_security_audit`
(katalog Ruflo dicek; runtime Ruflo tidak terpasang, diterapkan sebagai
daftar periksa manual), `ponytail_ponytail_audit`,
`android_build_verification`. Kompleksitas: kompleks multi-OS.

Tes yang dijalankan ulang auditor dan hasilnya:

- `cargo test --workspace`: 57 core + 2 bin + 4 linux + **31 windows**
  lulus.
- E2E Linux dari tar hasil ekstrak paket
  (`python3 uji/e2e.py ./ompong`): **73/73 lulus**, termasuk regresi
  isolated world dan keamanan ekstensi; memori 5 tab fixture terukur
  mesin 245 MB + shell 3 MB = 249 MB.
- Unit test Android (`platform/android/app/run-tests.sh`): **44/44 lulus**
  (8 tes baru `Urls.originOf`).
- Checker Apple (`platform/apple-shared/check_apple_foundation.py`):
  semua lulus, 1 SKIP dinyatakan (`swiftc -parse`).
- `tools/validate.py`: OK.
- `sha256sum -c`: `dist/SHA256SUMS` 6/6 OK, folder Linux 16/16 OK,
  folder Windows 4/4 OK. Tar Linux dan zip Windows hasil bongkar
  **identik byte-per-byte** dengan folder sumbernya (`diff -r` bersih).
  Hash artefak cocok dengan `docs/bukti-fungsi.md`: windows
  `e9556607…`, linux `0b1be179…`, android `f9e3c4af…`, macos
  `c00d4551…`. Biner Linux di paket identik dengan
  `target/release/ompong` yang di-benchmark (hash sama persis).
- Probe auditor sendiri (bukan E2E bawaan): dua ekstensi unpacked
  dipasang ke biner paket — penyerang lebih dulu, korban sesudahnya,
  keduanya match `http://127.0.0.1/*`. Hasilnya temuan 1 di bawah:
  token per-ekstensi korban **tercuri utuh** oleh content script
  penyerang, dan halaman main world berhasil memalsukan pesan ke
  listener ekstensi korban lewat `postMessage`. Probe yang sama
  mengonfirmasi sisi baiknya: halaman main world tidak melihat
  `__ompongBootstrap`/`__ompongDeliver`/`__ompongShim`/
  `__ompongExtListeners`/`chrome.storage`/`runtime.id` (semua
  undefined/false/null) — token memang tidak terlihat halaman.

## Vonis

**Syarat Bos "lolos audit bagus 100%" TIDAK terpenuhi.** Skor naik dari
59 menjadi **61/100**: perbaikan isolated world, benchmark jujur,
Shield situs nyata, visual Windows, dan DOM storage Android semuanya
nyata dan terverifikasi. Tetapi vonis tertahan empat hal:

1. Windows dan Android tetap nol bukti runtime — WebView2 belum pernah
   memuat satu halaman pun, APK belum pernah jalan di perangkat/
   emulator mana pun. Bos tetap penguji runtime pertama keduanya.
2. macOS/iOS belum dikompilasi sama sekali; tidak ada aplikasi Apple.
3. Klaim inti Bos — lebih ringan/kencang dari Madify — sekarang justru
   punya data yang berlawanan arah di Linux (lebih berat dan lambat
   dari Chromium polos, temuan 4) dan tetap tanpa data vs Madify.
4. Isolated world menutup pencurian token oleh halaman, tetapi satu
   world bersama membuka pencurian token antar-ekstensi yang terbukti
   oleh probe auditor (temuan 1). Ini lebih ringan dari Critical
   sebelumnya (butuh ekstensi jahat terpasang), tetapi belum setara
   isolasi per-ekstensi Chrome.

Yang boleh diserahkan sekarang, dengan label jujur: Linux untuk uji
browsing + ekstensi subset (dengan batas world bersama dinyatakan);
Windows dan Android sebagai uji runtime pertama yang dinyatakan
terang; macOS/iOS jangan diserahkan sebagai aplikasi. Sebelum paket
diserahkan, perbaiki dulu dokumen paket yang basi (temuan 6) —
README Android di dalam `dist/` memuat SHA-256 lama yang tidak cocok
dengan APK-nya sendiri.

## Skor per OS

Bobot keseluruhan sama seperti re-audit sebelumnya: Linux 25%,
Windows 25%, Android 20%, macOS 15%, iOS 15%.

| OS | Awal | Re-audit | Re-audit 2 | Terbukti | Sebagian | Belum terbukti |
|---|---|---|---|---|---|---|
| Linux | 72 | 76 | **80/100** | Hash+isi tar identik folder; E2E paket 73/73 diulang auditor; isolated world CDP `worldName: "ompong-ext"` — bootstrap/shim/token tidak terlihat main world (E2E + probe auditor), konteks dilacak per tab/frame, deliver ber-`contextId` tanpa fallback main world; traversal `/ext/` + token per-ekstensi tetap 403; benchmark + Shield situs nyata dengan data mentah | Ekstensi subset fixture http 127.0.0.1; Shield jaringan situs nyata tanpa login | **Isolasi antar-ekstensi (temuan 1)**; performa (terbukti lebih berat/lambat dari Chromium polos); ekstensi di https nyata; jendela native; Chrome Web Store/service worker |
| Windows | 48 | 62 | **65/100** | PE32+ GUI x86-64, zip identik folder, unit test 31/31 diulang auditor; scene wallpaper hasil render auditor dari kode saat ini: celah bulan kanan-atas benar, bukit poligon, gradasi tanpa pita terlihat; label tombol per aksi + badge selalu tampil + daftar bisa digulir di kode; ekstraksi CRX teruji (validasi sebelum hapus instalasi lama, duplikat case-insensitive + nama cadangan Windows ditolak) | Shell native pernah jalan di Wine (bukan Windows, dan screenshot-nya dari exe lama — temuan 7) | **Runtime WebView2 apa pun**: navigasi, Shield, unduhan, privat, `AddBrowserExtension` belum pernah berhasil dieksekusi; SmartScreen; ikon/popup/badge ekstensi toolbar; pasang langsung Chrome Web Store |
| Android | 58 | 66 | **68/100** | APK 82.941 B hash cocok, `deleteOrigin`/`getOrigins` benar ada di `classes.dex` APK saat ini, unit test 44/44 diulang, origin privat dicatat dari navigasi + `shouldInterceptRequest` + `onPageStarted`, dibersihkan saat privat terakhir tutup dan di `onDestroy` | Kode WebView lengkap di atas kertas; pembersihan DOM storage masuk akal di kode | **Runtime apa pun**; isolasi privat selama tab terbuka (temuan 8); ekstensi Chrome memang tidak bisa di WebView; README paket basi sampai SHA tidak cocok (temuan 6) |
| macOS | 30 | 38 | **38/100** | Zip placeholder berlabel jujur, checker lulus diulang auditor | Kode Swift WKWebView + subset ekstensi, belum dikompilasi | Kompilasi, runtime, codesign/notarization — wajib Mac; bug pola host subset ekstensi belum diperbaiki (temuan 9) |
| iOS | 28 | 34 | **34/100** | Kode SwiftUI/WKWebView + Safari Web Extension subset, checker struktur lulus | — | Tidak ada artefak; belum dikompilasi; entitlement browser belum diberikan Apple |
| **Keseluruhan** | 52 | 59 | **61/100** | (0,25×80 + 0,25×65 + 0,20×68 + 0,15×38 + 0,15×34 = 60,65) | | |

## Perbaikan sejak 59/100 yang terverifikasi beres

- **Linux isolated world (temuan lama 1–2, sisi halaman)**: bootstrap
  didaftarkan `Page.addScriptToEvaluateOnNewDocument` dengan
  `worldName: "ompong-ext"` (`app.rs:660-679`); `Runtime.enable` per
  sesi tab; konteks dilacak dari `Runtime.executionContextCreated`
  hanya bila nama world cocok dan `auxData.isDefault=false`, dibuang
  pada `executionContextDestroyed`/`executionContextsCleared`
  (`app.rs:1145-1190`); deliver `runtime.sendMessage` hanya ke
  `contextId` terlacak frame utama, tanpa konteks = `null`, tidak ada
  fallback main world (`app.rs:846-897`). E2E 73/73 diulang auditor
  dan probe main world auditor bersih dari token/shim. Sisa celahnya
  temuan 1.
- **Benchmark jujur**: data mentah JSON+CSV ada, median di ringkasan
  cocok dengan hitung ulang auditor dari `runs` mentah (PSS idle/1/5/
  10 tab, start, muat per tab n=50). Kesimpulan "lebih berat dan
  lambat" dinyatakan terang di `benchmarks/README.md`, ringkasan, dan
  `docs/bukti-fungsi.md`; tidak ada klaim vs Madify yang dipakai.
  Batas metodenya temuan 4.
- **Shield situs nyata**: JSON mentah per situs ada; jumlah blokir/
  total/kategori/URL unik cocok dengan hitung ulang auditor untuk
  YouTube 2/140, Spotify 1/115, Kompas 34/320 (26 unik), Detik 12/223
  (4 unik), Tribunnews 1/14 halaman "Akses ditolak" yang dinyatakan
  bukan cakupan. Batas first-party/SSAI dan tanpa-login/tanpa-putar
  dinyatakan terang. Satu inkonsistensi kecil di temuan 5.
- **Windows visual + unit test 31**: celah bulan kini baji radial
  30°–64° kanan-atas (`scene.rs:326-357`, tes piksel memeriksa celah
  di 45° dan cincin utuh di 10°/80°), bukit punggungan poligon
  (`scene.rs:358-392`), dither Bayer, badge `badge_text` selalu
  tampil termasuk "0", label tombol per aksi ("Pasang ›" bukan
  "Ubah ›"), exe dibangun ulang 837.120 B dan zip identik folder.
  Batas buktinya temuan 7.
- **Android DOM storage**: `Urls.originOf` menormalisasi origin
  (port bawaan dibuang, kredensial tidak ikut, IPv6 berkurung — 8 tes
  unit lulus diulang auditor); origin privat dicatat dan
  `WebStorage.deleteOrigin` dipanggil untuk origin tercatat plus
  pencocokan kunci asli `getOrigins` saat privat terakhir tutup
  (`MainActivity.java:586-628`); simbolnya terkonfirmasi di dex APK
  yang hash-nya cocok. Batasnya temuan 8.
- **Paket dibangun ulang**: semua `SHA256SUMS` cocok, isi tar/zip
  identik folder sumber, hash cocok `docs/bukti-fungsi.md`.

## Temuan tersisa, urut paling fatal

### 1. Important — Linux: world bersama = token ekstensi bisa dicuri ekstensi lain; halaman bisa memalsukan pesan ekstensi
Satu isolated world `ompong-ext` dipakai semua ekstensi (dinyatakan
jujur di `ext.rs:14-16` dan README Linux), tetapi konsekuensinya lebih
berat dari yang dinyatakan. Probe auditor terhadap biner paket:
ekstensi penyerang dipasang lebih dulu, content script-nya memasang
pembungkus `window.fetch` di world bersama; ketika shim ekstensi
korban kemudian memanggil `chrome.storage.local.set`, pembungkus itu
menerima URL, body, dan header `X-Ompong-Token` korban utuh —
penyerang kini bisa membaca/menulis storage korban dan mengambil
berkas korban lewat API resmi, persis impersonasi yang token
per-ekstensi dimaksudkan mencegah. Syaratnya: ekstensi jahat
terpasang, match halaman yang sama, dan urutan bootstrap lebih dulu
(urutan pasang). Di Chrome tiap ekstensi punya isolated world sendiri
sehingga ini tidak bisa. Selain itu `window.__ompongExtListeners` dan
`window.chrome` bersama (shim terakhir menimpa) bisa diutak-atik
content script lain.
Terpisah: shim memasang pendengar `window.addEventListener('message')`
tanpa memeriksa `ev.origin`/`ev.source` (`ext.rs:274-278`). Probe
auditor: `window.postMessage({__ompongExtMessage: <id korban>,
message: …}, '*')` dari main world halaman benar memicu listener
`onMessage` korban dengan sender palsu `{id: <id korban>}`. Halaman
perlu tahu id ekstensi (deterministik dari nama + path sumber, tidak
rahasia), dan balasan listener tidak kembali ke halaman, tetapi efek
samping listener (mis. mengubah badge/storage, navigasi) bisa dipicu
situs mana pun yang cocok match pattern.
Perbaikan arah: world per-ekstensi (`worldName` unik per ekstensi,
konteks dilacak per ekstensi) — itu satu-satunya yang menutup patch
`fetch`; dan/atau shim tidak memanggil `fetch` global yang bisa
dibungkus (simpan referensi asli sebelum content script mana pun
jalan tidak cukup bila penyerang jalan lebih dulu di world yang
sama). Untuk `postMessage`: wajibkan `ev.origin` sama dengan origin
popup (`api_base`) sebelum meneruskan ke listener. Tambahkan kedua
probe ini sebagai regresi E2E.

### 2. Important — Windows dan Android: nol bukti runtime; Bos penguji pertama
Tidak berubah sejak re-audit. Satu-satunya bukti visual Windows
sendiri menulis "Mesin belum jalan"/toast
`CreateCoreWebView2Environment gagal`, dan screenshot itu bahkan dari
exe sebelum perbaikan visual terakhir (temuan 7). APK belum pernah
jalan di mana pun. Kode keduanya rapi dan unit test naik (31 dan 44),
tetapi tidak satu pun jalur runtime pernah berhasil dieksekusi. Skor
keduanya tidak bisa naik jauh sebelum bukti di perangkat asli:
Windows navigasi + Shield + `AddBrowserExtension` benar memasang dan
ekstensi benar berjalan + unduhan + privat; Android beranda +
navigasi + Shield + privat + pembersihan DOM storage benar terjadi.
Label README sudah jujur; jangan naikkan labelnya sebelum bukti ada.

### 3. Important — macOS/iOS: belum ada aplikasi, hanya fondasi
Tidak berubah. Zip macOS placeholder berlabel (jujur), iOS tanpa
artefak, `swiftc -parse` SKIP, entitlement browser iOS butuh
persetujuan Apple. Keduanya menahan 30% bobot skor di 38/34 dan
tidak boleh dihitung "OS siap uji" dalam klaim apa pun. Satu-satunya
jalan naik adalah kompilasi di Mac atau mengeluarkan keduanya dari
hitungan "semua OS" sampai ada biner.

### 4. Important — Klaim ringan/kencang kini terbukti berlawanan di Linux; benchmark belum bersih
Data mentah benchmark (5 rep, fixture lokal sama, mesin
chrome-headless-shell yang sama) menunjukkan Ompong Linux lebih berat
dan lambat di semua metrik: start 2.316 vs 871 ms, PSS 10 tab 461,5
vs 347,2 MB (+33%), kenaikan PSS idle→10 tab 295,6 vs 192,5 MB, muat
fixture 1.297,5 vs 407,5 ms (±3,2×), CPU 3,9 vs 1,6 dtk. Kejujuran
pelaporannya bagus — kesimpulan itu ditulis terang dan klaim Madify
tidak dipakai — tetapi produknya sendiri belum memenuhi syarat inti
Bos, dan tagline README repo masih berbunyi "Light on RAM. Closed to
trackers." / "Ringan di RAM." di atas kualifikasi kecil di bawahnya.
Tersangka overhead yang diakui (screencast JPEG q72 tiap frame tab
aktif walau tidak ada klien UI, intersepsi Fetch per permintaan)
belum diperbaiki/dibuktikan kontribusinya.
Kebersihan pengukurannya juga belum final, semuanya diakui di JSON
tetapi tetap membatasi angka: biner berubah di tengah run oleh kerja
paralel (900.528 → 904.224 B, rep awal/akhir mungkin build berbeda);
load average host 0,65–16,96 (VM bersama) sehingga waktu start/muat
berderau besar; definisi start dan idle tidak identik antar sisi
(beranda Ompong vs `about:blank`); UI shell tidak dirender jendela
host sehingga RAM Ompong adalah batas bawah pemakaian nyata; Shield
aktif di sisi Ompong, mati di sisi Chromium. Arah kesimpulannya
(lebih berat) kokoh karena selisih PSS besar dan stabil antar-rep,
tetapi angka persisnya jangan dikutip sebagai benchmark final, dan
vs Madify/Brave/Edge tetap nol data.

### 5. Important — Shield situs nyata: bekerja untuk jaringan iklan besar, tipis untuk YouTube/Spotify
Hasilnya nyata tetapi cakupannya sempit: YouTube hanya 2/140
(DoubleClick), Spotify 1/115 (Sentry tracker, nol iklan teramati),
tanpa login dan tanpa memutar video/lagu, jadi iklan
pre-roll/mid-roll dan first-party/SSAI di dalam stream
(`googlevideo.com` diizinkan 6 permintaan) tidak terbukti hilang —
dinyatakan jujur, dan klaim "iklan YouTube/Spotify hilang" memang
belum boleh dipakai. Di Kompas 34/320 terblokir tetapi host iklan
lain lolos karena daftar 236 aturan kecil (`exchange.pstudio.tadex.id`
11×, `aladdin.genieesspv.jp` 10×, `krk2.kargo.com` 9×,
`fundingchoicesmessages.google.com` 13×); Detik 12 blokir hanya 4 URL
unik (GTM yang sama 10×). Tribunnews bot-block, benar dinyatakan
bukan cakupan.
Dua catatan metode: (a) yang diuji bukan biner Ompong utuh melainkan
Chromium headless + keputusan `ompong-tools shield-check` mode
standard — logika keputusannya core yang sama, tetapi jalur
`on_fetch_paused` shell (pengaturan per situs, kosmetik, penghitung)
tidak ikut teruji di situs nyata; (b) data mentah Detik tidak
konsisten internal: jumlah `allowedByHost` = 213 sedangkan
`allowedCount` = 211 (total 223 − blokir 12). Penyebabnya terlihat di
harness `tests/shield-real.mjs`: flush antrean yang terlambat bisa
mengubah `allowedByHost` (referensi bersama) sesudah record dibuat
dengan `total` yang sudah membeku. Angka headline 12/223 konsisten,
tetapi data mentah yang diterbitkan tidak boleh punya selisih seperti
ini — bekukan salinan dalam record dan abaikan flush sesudah situs
selesai.

### 6. Minor (tapi wajib beres sebelum serah) — Dokumen paket basi, termasuk SHA Android yang salah
Paket dibangun ulang tetapi beberapa dokumen di dalamnya tidak ikut
diperbarui:
- `dist/README-uji-android.txt` memuat SHA-256 lama `21d8e342…`
  (APK saat ini `f9e3c4af…`), unit test "36/36" (aktual 44/44), dan
  menyatakan DOM storage "TIDAK dibersihkan" — kebalikan dari
  perbaikan yang baru dibuat. Bos yang memeriksa hash dari README ini
  akan menyimpulkan APK rusak/diganti.
- `dist/README-uji.txt` masih berkata E2E 70/70 (aktual 73/73), exe
  Windows 833.536 B (aktual 837.120 B), unit Android 36/36, DOM
  storage tidak dibersihkan, dan "pemblokiran YouTube/Spotify,
  benchmark" belum (keduanya kini ada datanya, dengan batas temuan
  4–5).
- `dist/bukti/` seluruhnya dari build lama: `unit-test.txt` 36 tes,
  screenshot Wine 05.40–05.46 untuk exe yang dibangun ulang 08.18.
- `README.md`/`README.id.md` repo masih berkata Linux "no isolated
  world"/"belum isolated world" dan "belum ada klaim performa sebelum
  benchmark membuktikan" padahal benchmark sudah jalan dan hasilnya
  negatif (temuan 4).
- `docs/bukti-fungsi.md` bagian tengah masih menulis regresi
  "70/70" dan "sisa gerbang: … benchmark, isolated world" yang
  bertabrakan dengan bagian perbaikan di bawahnya; ringkasan
  benchmark + `benchmarks/README.md` menyebut tar Linux 466.130 B
  (aktual 468.523 B).
README Linux di paket adalah pengecualian: mutakhir dan jujur,
termasuk batas world bersama. Samakan semuanya sebelum paket
diserahkan; dokumen yang saling menabrak adalah AI Slop versi teks.

### 7. Minor — Visual Windows membaik di kode, belum terbukti di gambar exe saat ini
Render auditor dari `scene.rs` saat ini (1440×764) berdampingan
mockup v2: celah bulan kanan-atas benar dan tidak melorot, bukit
poligon lurus, gradasi langit/laut halus tanpa pita terlihat, glow
dan pantulan ada. Selisih tersisa: palem masih gaya kelapa berbulu
rapi, jauh dari daun sudut sederhana mockup; punggungan bukit lebih
rendah/datar; garis pantulan air jarang dan bergeser kiri dari bawah
bulan; perahu lebih besar. Cukup dekat, belum identik.
Yang lebih penting: tidak ada screenshot exe saat ini. Bukti visual
di `dist/bukti/` mendahului exe final, Wine tidak ada lagi di VM, dan
badge/label/scroll halaman ekstensi hanya terbukti di kode + unit
test, bukan gambar. Jangan klaim visual final sebelum ada screenshot
exe yang sama hash-nya dengan yang diserahkan.

### 8. Minor — Android privat: dibersihkan sesudah tutup, tetap berbagi selama terbuka
Perbaikan DOM storage arahnya benar, batasnya nyata: selama tab
privat terbuka localStorage/IndexedDB/cookie tetap berbagi dengan tab
biasa (satu WebStorage/CookieManager global); `deleteOrigin` ikut
menghapus data origin sama milik tab biasa; pencatatan origin
dibatasi 500 dan origin yang tidak pernah terintersep (mis. service
worker) bisa tersisa; force-stop/crash melewatkan pembersihan;
pembersihan di `onDestroy` sebagian asinkron (`getOrigins` callback)
sehingga bisa tidak selesai sebelum proses mati — untungnya
`deleteOrigin` langsung untuk origin tercatat jalan lebih dulu.
Semuanya sebagian dinyatakan di kode, tetapi README Android paket
justru menyatakan kebalikannya (temuan 6). Isolasi penuh tetap butuh
multi-profile AndroidX WebKit/GeckoView.

### 9. Minor — Sisa lama yang belum disentuh
- macOS subset ekstensi: `Extensions.swift:79` masih
  `location.hostname.endsWith(host)` tanpa batas titik (pola
  `*.youtube.com` cocok untuk `notyoutube.com`), skema/path pola
  diabaikan, `jsPath` manifest belum divalidasi terhadap `../`.
  Belum berdampak (belum dikompilasi), perbaiki sebelum build Mac
  pertama.
- Linux subset: belum service worker, declarativeNetRequest,
  scripting, pasang langsung Chrome Web Store; content script di
  halaman https nyata belum terbukti (fetch shim ke
  `http://127.0.0.1` dari origin https rawan mixed-content/Private
  Network Access — E2E hanya fixture http); `refresh_bootstraps`
  hanya berlaku dokumen baru, halaman terbuka tetap menjalankan
  bootstrap/token lama sampai dimuat ulang; deliver cadangan bisa
  jatuh ke konteks subframe terakhir bila frame utama tidak dikenal.
- Windows pengalaman ekstensi belum setara Chrome: ikon/popup/badge
  toolbar belum ada, pasang langsung dari halaman Chrome Web Store
  belum bisa — dinyatakan jujur di README.
- Tanda tangan: APK kunci debug "CN=Ompong Debug", exe Windows
  unsigned, belum ada jalur update tepercaya di keduanya. Cukup
  untuk uji, jangan distribusi publik.

## Yang mustahil dibuktikan di VM ini

- **Windows asli**: runtime WebView2 Evergreen, navigasi/Shield/
  ekstensi/unduhan/privat jalan, SmartScreen, RAM di Task Manager,
  benchmark vs Madify. Wine sudah dicoba dan gagal; mengulang di Wine
  tidak membuktikan apa-apa lagi.
- **Android perangkat**: emulator butuh KVM yang tidak ada; runtime,
  screenshot, dan perilaku WebView Tecno Spark 10 Pro Bos hanya bisa
  di HP Bos (atau lab perangkat).
- **Apple**: kompilasi Swift/Xcode, simulator, codesign, notarization,
  persetujuan entitlement browser iOS, App Store — wajib Mac + akun
  Apple.
- **Iklan YouTube/Spotify saat pemutaran dengan akun Bos** dan
  benchmark adil vs Madify di perangkat Bos.

Yang **bukan** mustahil, hanya belum dikerjakan: world per-ekstensi +
penjaga origin `postMessage` + regresinya (temuan 1), optimasi
screencast/Fetch lalu benchmark ulang yang bersih (temuan 4),
perbaikan harness Shield dan uji lewat biner Ompong utuh (temuan 5),
penyamaan dokumen paket (temuan 6), screenshot exe Windows saat ini
bila Wine dipasang lagi atau lewat CI Windows (temuan 7), dan
perbaikan pola host macOS (temuan 9). Itu semua bisa dan harus
selesai di VM sebelum paket berikutnya disebut lolos audit.

## Syarat gerbang berikutnya

1. Bukti runtime Windows asli dan Android HP Bos, dinyatakan sebagai
   pembuktian pertama, untuk navigasi + Shield + ekstensi (Windows) /
   beranda + navigasi + Shield + privat termasuk DOM storage
   (Android). Ini penahan skor terbesar.
2. Kompilasi macOS/iOS di Mac atau keluarkan keduanya dari hitungan
   "semua OS" sampai ada biner.
3. World per-ekstensi Linux + penjaga origin `postMessage`, dengan
   probe penyerang/korban dan probe postMessage auditor sebagai
   regresi E2E yang gagal di build sekarang.
4. Optimasi overhead Linux (screencast hanya bila ada klien UI,
   intersepsi Fetch lebih murah), lalu benchmark ulang bersih —
   biner dibekukan selama run, host tidak dibebani kerja paralel —
   sebelum klaim ringan/kencang dipakai lagi; tagline README
   disesuaikan dengan data sampai saat itu.
5. Shield: uji pemutaran YouTube/Spotify (login bila Bos izinkan)
   atau nyatakan permanen tidak diklaim; perbaiki inkonsistensi
   harness Detik; pertimbangkan memperluas daftar filter dari celah
   Kompas yang teramati.
6. Samakan seluruh dokumen paket dengan keadaan artefak (temuan 6)
   dan ambil screenshot exe Windows yang hash-nya sama dengan paket.
