# Ompong Browser — Arsitektur Performa & Jaringan

> ditandai **TERBUKTI** (fakta platform dari dokumentasi resmi) atau
> **BELUM TERBUKTI** (klaim/perkiraan yang wajib diuji spike).


## 1. Kebenaran platform yang tidak bisa dinegosiasi

### 1.1 Windows — WebView2

- **TERBUKTI**: WebView2 adalah kontrol berbasis Microsoft Edge/Chromium;
  runtime-nya terpisah dari aplikasi (Evergreen runtime yang diperbarui
  Microsoft, atau Fixed Version yang dibundel sendiri). Installer aplikasi
  bisa sangat kecil *karena* mesinnya tidak ikut di dalam installer.
- **TERBUKTI**: Ekstensi browser didukung sejak SDK/Runtime 120 (Des 2023)
  lewat `AreBrowserExtensionsEnabled` + `AddBrowserExtension`/
  `AddBrowserExtensionAsync` pada profil. Yang dipasang adalah folder
  ekstensi *unpacked* dari disk lokal; isi ekstensi tidak disalin ke folder
  data pengguna, dan mengubah isi folder setelah pasang membuat ekstensi
  terlepas dari profil.
- **TERBUKTI**: Ekstensi yang butuh UI (ikon, badge, popup) bisa dimuat
  tetapi **kehilangan titik masuk UI**-nya karena WebView2 tidak menyediakan
  chrome browser untuk menampungnya. Artinya Ompong wajib membangun sendiri:
  toolbar ekstensi, popup host, halaman opsi, badge, menu konteks ekstensi,
  dan alur izin. Tanpa itu "ekstensi bisa dipasang" ≠ "ekstensi bisa dipakai".
- **TERBUKTI**: Halaman internal seperti `edge://extensions` tidak tersedia
  di WebView2; manajer ekstensi harus UI buatan sendiri.
- **TERBUKTI**: `WebResourceRequested` hanya menyala untuk filter yang
  didaftarkan, dan request **terblokir sampai handler selesai** (atau
  deferral diselesaikan). Handler berjalan di thread UI aplikasi host.
  Ini fakta kunci untuk §5.1.
- **BELUM TERBUKTI**: Seberapa lengkap API `chrome.*` yang benar-benar
  bekerja untuk ekstensi populer tertentu (uBlock Origin Lite, Bitwarden,
  Dark Reader, dsb.) di WebView2 versi runtime yang terpasang di mesin Bos.
  Dokumentasi tidak menjanjikan paritas Chrome; ini wajib matriks uji (§10, S2).
- Catatan login: Google menonaktifkan autentikasi Google di webview
  tertanam (termasuk WebView2) menurut dokumentasi Microsoft. Alur
  "Sign in with Google" di dalam tab bisa gagal bukan karena bug Ompong;
  perlu strategi (browser sistem untuk OAuth) dan pesan jujur ke pengguna.

### 1.2 macOS — WKWebView vs CEF

- **TERBUKTI**: WKWebView memakai WebKit sistem; app tipis, update mesin
  mengikuti macOS. Tidak ada dukungan memasang ekstensi Chrome/MV3.
- **TERBUKTI**: Safari Web Extensions adalah model ekstensi Apple untuk
  Safari (dibundel dalam app penampung, didistribusikan lewat App Store);
  itu bukan mekanisme "pengguna memasang ekstensi Chrome ke browser pihak
  ketiga". Browser pihak ketiga di macOS yang ingin ekstensi ala Chrome
  pada praktiknya memakai Chromium/CEF.
- Keputusan adapter: macOS memakai **CEF Chrome-style / shell Chromium**
  agar ekstensi Chrome bisa dipasang langsung. WKWebView tidak dipilih
  karena tidak mendukung ekstensi Chrome. Tukar tambah dinyatakan terang-
  terangan: disk terpasang ratusan MB, RAM di atas webview sistem, dan
  update keamanan mesin menjadi tanggung jawab Ompong; gerbang spike
  §10 (ukuran, RAM idle/10 tab, ekstensi nyata, tambalan) menentukan rilis.

### 1.3 Linux — tidak ada WebView2, tidak ada WKWebView sistem yang setara

Pilihan nyata:

| Opsi | Ringan? | Ekstensi Chrome? | Harga |
|---|---|---|---|
| WebKitGTK | Relatif (mesin sistem/distro) | Tidak | Paritas web & performa di bawah Chromium untuk situs berat; versi mesin tergantung distro. |
| CEF (Alloy runtime) | Tidak (bundel Chromium) | Sebagian kecil API; kebanyakan ekstensi tidak bekerja penuh | Disk/RAM besar; UI tab dsb. bangun sendiri. |
| CEF (Chrome runtime) | Tidak | Terbaik di kelas embed: memakai lapisan UI Chrome sehingga fitur chrome-layer (termasuk ekstensi) jauh lebih lengkap | Wajib framework Views Chromium; kustomisasi tampilan bersih ala Madify jadi terbatas/berlawanan arah; tidak mendukung off-screen rendering menurut dokumentasi CEF. |
| Chromium fork (patch sendiri) | Tidak | Terbaik | Beban patch keamanan mingguan, build farm, signing, update delta — ini proyek browser penuh, bukan shell tipis. |
| Gecko (embed) | Tidak | WebExtensions Firefox, bukan Chrome | Embedding Gecko di desktop bukan jalur produk yang didukung Mozilla setara GeckoView Android. |

- **TERBUKTI** (dokumentasi CEF): CEF3 multi-proses berbasis Chromium;
  Alloy runtime = Content API, Chrome runtime = lapisan UI Chrome lengkap
  (sejak 2020). Fitur chrome-layer seperti ekstensi, autofill, dialog
  perangkat hidup di lapisan Chrome, bukan di Content API.
- **BELUM TERBUKTI**: angka disk/RAM CEF versi tertentu untuk build Ompong;
  orde ratusan MB terpasang adalah perkiraan umum yang wajib diukur di spike.

### 1.4 Android — WebView vs GeckoView vs Chromium fork

- **TERBUKTI**: Android System WebView tidak menyediakan API memasang
  ekstensi Chrome. Intersep request (`shouldInterceptRequest`) bukan
  ekstensi; itu hook host yang mahal bila dipakai per-request (§5.1 berlaku
  juga di sini).
- **TERBUKTI**: GeckoView (mesin Gecko Mozilla, dipakai Firefox Android)
  mendukung WebExtensions nyata (katalog AMO, termasuk pemblokir konten
  sungguhan), karena mesinnya dibundel di dalam APK — harga: APK membesar
  puluhan MB per ABI dan RAM awal lebih tinggi dari WebView sistem.
- Chromium fork Android (pola Kiwi/Yandex) bisa mem-patch dukungan ekstensi
  Chrome, tetapi mewarisi beban patch keamanan Chromium penuh dan risiko
  tertinggal siklus patch. **Tidak direkomendasikan** untuk tim kecil kecuali
  Bos secara eksplisit memilihnya dengan sadar biaya.
- Perangkat uji Bos (Tecno Spark 10 Pro, Helio G88, RAM terbatas kelas
  menengah-bawah) adalah patokan jujur: anggaran Android harus lulus di
  perangkat itu, bukan di emulator flagship.

### 1.5 iOS — WebKit wajib, ekstensi Chrome tidak bisa

- **TERBUKTI**: App Store Review Guideline 2.5.6 mewajibkan app browsing
  memakai framework WebKit dan JavaScript WebKit yang sesuai. Pengecualian
  mesin alternatif ada untuk wilayah tertentu (EEA sejak Mar 2024, dan
  perkembangan yurisdiksi lain) lewat entitlement khusus — di luar itu,
  termasuk Indonesia, WKWebView adalah satu-satunya jalur yang bisa
  dirilis normal. Chrome/Firefox/Edge di iOS pun kulit di atas WebKit.
- **TERBUKTI**: Safari Web Extensions di iOS menempel ke Safari, bukan ke
  browser pihak ketiga. Browser pihak ketiga bisa membangun fitur mirip
  ekstensi di atas WKWebView (content blocker `WKContentRuleList`, user
  script, dsb.) dan katalog sendiri, tetapi itu **bukan** memasang ekstensi
  Chrome Web Store dan tidak menjalankan service worker MV3 Chrome.
- Konsekuensi produk: di iOS janjinya "pemblokir konten + userscript
  terbatas buatan Ompong", bukan "ekstensi Chrome". Menulis sebaliknya di
  halaman produk adalah klaim palsu.
- Browser default iOS butuh entitlement `com.apple.developer.web-browser`
  dan memenuhi kriteria Apple (skema http/https, bukan UIWebView, dsb.).

### 1.6 Ringkasan engine adapter per OS

Satu core Rust bersama, satu adapter per OS, dipilih demi prioritas
ekstensi bisa dipasang langsung — bukan satu mesin untuk semua OS:

| OS | Engine adapter | Ekstensi yang jujur dijanjikan | Tukar tambah / gerbang |
|---|---|---|---|
| Windows | **WebView2 Evergreen** | MV3 unpacked/CWS dengan UI host buatan Ompong; paritas API per-ekstensi dibuktikan matriks | Runtime milik Microsoft; versi minimum ditetapkan |
| macOS | **CEF Chrome-style / shell Chromium** | Ekstensi Chrome lewat lapisan Chrome; dibuktikan per ekstensi | Disk ratusan MB, RAM di atas WKWebView, update mesin tanggung jawab Ompong |
| Linux | **CEF Chrome-style / shell Chromium** | Ekstensi Chrome lewat lapisan Chrome; dibuktikan per ekstensi | Sama seperti macOS; WebKitGTK tidak dipilih (tanpa ekstensi Chrome) |
| Android | **Berbasis Chromium atau GeckoView** (spike) | Target WebExtensions/ekstensi ala Chrome yang bisa dipasang; WebView sistem saja tidak cukup | APK/RAM awal lebih besar; wajib lulus di HP RAM terbatas Bos |
| iOS | **WKWebView + konverter Safari Web Extension** | Hanya subset hasil konversi; bukan ekstensi Chrome apa adanya | Tidak ada jalur normal di luar pengecualian wilayah |

Tidak ada OS yang diklaim "100% ekstensi jalan" sebelum matriks
kompatibilitas dan gerbang spike membuktikannya.

Prinsip penamaan edisi agar tidak AI Slop: jangan satu nama janji untuk
semua. Contoh jujur: "Ompong Windows — ekstensi MV3", "Ompong iOS —
pemblokir bawaan". Identitas visual boleh sama; kemampuan ditulis per OS.

---

## 2. Arsitektur berlapis

Tujuan lapisan: shell dan kebijakan (tab governor, filter, anggaran) ditulis
sekali dalam Rust sejauh mungkin; yang berbeda per OS hanya adapter mesin
dan UI native. UI **native** (Win32 di Windows, AppKit/UIKit, GTK/Qt atau
native Linux, Android Views/Compose) — bukan UI web di dalam webview,
karena UI web menambah renderer, RAM, dan latensi input, serta mengaburkan
pengukuran "ringan".

```
┌──────────────────────────────────────────────────────────────┐
│ L5  UI native per OS (tab strip, omnibox, menu, popup host)  │
├──────────────────────────────────────────────────────────────┤
│ L4  Kebijakan: Tab Governor │ Extension Budget │ Filter      │
│     Policy │ Privacy Policy │ Update Policy                  │
├──────────────────────────────────────────────────────────────┤
│ L3  Inti Rust bersama: sesi/tab model, riwayat, bookmark,    │
│     unduhan, izin situs, profil, sinkronisasi (opsional)     │
├──────────────────────────────────────────────────────────────┤
│ L2  Adapter mesin (trait Engine): navigasi, lifecycle tab,   │
│     intersep deklaratif, ekstensi, DevTools, print, PDF      │
├──────────────┬──────────────┬──────────────┬─────────────────┤
│ WebView2     │ CEF/Chromium │ Chromium/    │ WKWebView +     │
│ (Windows)    │ (Linux/macOS)│ GeckoView    │ konverter Safari│
│              │              │ (Android)    │ (iOS)           │
├──────────────┴──────────────┴──────────────┴─────────────────┤
│ L1  Penyimpanan: profil per pengguna, cache HTTP (dikelola    │
│     mesin), state sesi (SQLite/berkas atomik), filter list   │
│ L0  OS: jaringan, DNS sistem/DoH mesin, GPU, sandbox proses  │
└──────────────────────────────────────────────────────────────┘
```

Aturan keras antar-lapisan:

1. **L4/L3 tidak boleh berada di jalur per-request.** Kebijakan filter
   dikompilasi menjadi aturan deklaratif yang dievaluasi mesin (lihat §5.2),
   bukan callback Rust per request. Pengecualian hanya untuk pola URL sempit
   yang benar-benar butuh keputusan host (mis. skema internal `ompong://`),
   dengan filter sesempit mungkin.
2. **Satu profil mesin per profil pengguna**, dipakai bersama semua tab
   profil itu. Membuat environment/profile WebView2 baru per tab menghancurkan
   berbagi cache, koneksi, dan proses; itu anti-pola performa sekaligus
   memori. Isolasi antar-profil (kerja/pribadi) = environment terpisah,
   dan itu memang mahal — batasi jumlah profil aktif bersamaan.
3. **State sesi ditulis inkremental dan atomik** (jurnal + snapshot),
   bukan serialisasi seluruh 500 tab tiap perubahan. Tab tertidur hanya
   metadata; memulihkan sesi tidak boleh memuat 500 renderer (§6).
4. **Tidak ada telemetri/analitik pihak ketiga di jalur kritis**, dan
   idealnya tidak ada sama sekali untuk janji privasi. Tanpa VPN (keputusan
   Bos) berarti jangan diam-diam mengganti DNS pengguna ke resolver Ompong;
   lihat §5.3.
5. **Update**: Windows mengandalkan Evergreen WebView2 (Microsoft yang
   menambal mesin — keunggulan keamanan nyata jalur ringan). Jalur CEF/
   GeckoView mewajibkan Ompong merilis update mesin mengikuti siklus
   upstream; keterlambatan = lubang keamanan yang diketahui publik.
   Ini biaya operasional, bukan sekadar ukuran installer.

---

## 3. Model proses

- **TERBUKTI**: Chromium/WebView2 multi-proses: proses browser, renderer
  per situs (site isolation), GPU, network service, utility, dan proses
  ekstensi/service worker. "Process-per-site" bukan fitur unik Madify;
  itu perilaku bawaan Chromium modern. Yang bisa diatur Ompong adalah
  **berapa banyak proses yang boleh hidup bersamaan** dan kapan renderer
  dibuang.
- Jangan mematikan site isolation demi RAM. Itu menukar keamanan
  (Spectre-class, kebocoran lintas situs) dengan angka benchmark.
  Penghematan sah datang dari discard/freeze, bukan dari menggabung
  situs tak tepercaya ke satu renderer.
- Cap renderer hidup (TARGET awal, dituning lewat §9): desktop RAM ≥8 GB:
  10–14 renderer tab + proses ekstensi teranggarkan (§7); RAM 4 GB: 6–8;
  Android kelas Helio G88: 3–5 sesi hidup. Di atas cap, tab latar tertua/
  terberat di-discard lebih dulu (§6), bukan dibiarkan menekan OS ke swap.
- Proses GPU: satu, bersama. Jangan `--disable-gpu` sebagai default
  (lihat §5.6); sediakan mode hemat daya eksplisit bila GPU bermasalah.
- Network service mesin dipakai apa adanya. Menulis proxy jaringan sendiri
  di Rust untuk "mempercepat" hampir pasti memperlambat (TLS, HTTP/2/3,
  cache, coalescing koneksi sudah dioptimalkan bertahun-tahun di Chromium)
  dan merusak privasi/keamanan. **Dilarang** kecuali untuk fitur yang
  memang membutuhkannya dan dibuktikan tidak menambah latensi.

---

## 4. Diagnosis lag jaringan Madify (hipotesis, bukan vonis)

Bos mengalami Madify "ngelag sekali secara jaringan". Tanpa pengukuran di
mesin Bos, penyebabnya **BELUM TERBUKTI**. Hipotesis terurut dari yang
paling mungkin untuk browser shell WebView2 kecil:

| # | Hipotesis | Gejala khas | Cara membuktikan/menolak |
|---|---|---|---|
| H1 | Intersep `WebResourceRequested` untuk semua request (adblock/filter) di UI thread; tiap request menunggu handler + pencocokan daftar filter di host | Semua situs lambat merata, CPU shell naik saat loading, halaman banyak subresource paling parah | Bandingkan loading dengan filter dimatikan; ukur waktu handler per request; hitung request/detik |
| H2 | Cache HTTP terlalu kecil (100 MB) untuk pola pakai Bos → thrashing, unduh ulang aset | Kunjungan ulang tidak lebih cepat dari kunjungan pertama; disk cache selalu penuh | Ukur hit ratio & byte jaringan kunjungan ke-2; coba cache lebih besar (§5.4) |
| H3 | Tab tidur 30 detik terlalu agresif → kembali ke tab = reload penuh; banyak tab bangun bersamaan = badai request | Lambat justru saat berpindah tab, bukan saat navigasi baru | Catat reload karena discard vs navigasi; ukur waktu pulih tab |
| H4 | Process-per-site tanpa cap + banyak tab/ekstensi → tekanan RAM, swap, CPU scheduler | Lag memburuk seiring jumlah tab; disk aktif tinggi | PSS total, hard page fault, commit charge saat lag |
| H5 | Ekstensi MV3 berat (service worker sering bangun, content script di semua halaman, DNR rule set besar) | Lambat sejak ekstensi tertentu dipasang; CPU ekstensi tinggi | Matriks ekstensi satu-satu (§7, §9) |
| H6 | DNS/DoH salah konfigurasi: resolver lambat, DoH ke server jauh, atau fallback berurutan | TTFB tinggi di situs baru, cepat di situs yang sudah ter-resolve | Ukur waktu DNS per navigasi; bandingkan resolver sistem vs DoH |
| H7 | HTTP/3/QUIC gagal (UDP diblokir ISP/router) dengan fallback lambat ke TCP | Situs besar (Google/YouTube/Facebook) terasa berat, situs kecil normal | Periksa protokol ternegosiasi; uji jaringan lain/hotspot |
| H8 | GPU dimatikan / raster perangkat lunak / driver bermasalah | Scroll & animasi patah-patah padahal jaringan selesai; CPU tinggi saat scroll | Periksa status GPU mesin; bandingkan GPU on/off |
| H9 | Profil di disk lambat/penuh, antivirus memindai folder profil/cache | Start dingin dan loading pertama sangat lambat | Waktu start dingin vs hangat; lokasi & sisa disk profil |
| H10 | Runtime WebView2 versi lama/bermasalah di mesin Bos | Lambat di semua app WebView2, Edge juga terasa berat | Catat versi runtime; bandingkan Edge di situs sama |

Pelajaran untuk Ompong: **jangan mengulang H1–H4 sebagai "fitur ringan".**
Cache kecil, tidur agresif, dan intersep total terlihat hemat di brosur
tetapi bisa terasa lambat di tangan pengguna. Ringan yang benar adalah
RAM/disk kecil *dengan* latensi yang tetap rendah — dua-duanya diukur.

---

## 5. Desain anti-lag jaringan (konkret)

### 5.1 Larangan utama: IPC/callback per request di jalur panas

- **TERBUKTI**: Di WebView2, request yang cocok dengan filter
  `WebResourceRequested` terblokir sampai handler (UI thread host) selesai
  atau deferral dituntaskan. Halaman modern memuat 50–300+ subresource;
  mengalikan biaya callback + pencocokan filter + kemungkinan alokasi
  string/URL per request adalah resep lag merata (H1).
- Aturan Ompong:
  1. **Default: tidak mendaftarkan filter `*` / `All`.** Tanpa filter,
     mesin menjalankan jaringan penuh kecepatannya sendiri.
  2. Filter host hanya untuk pola sempit: skema internal, halaman error
     kustom, unduhan tertentu, atau domain yang pengguna blokir manual
     dalam jumlah kecil — dan handler wajib O(1)-ish, tanpa I/O disk/
     jaringan, tanpa lock yang diperebutkan UI.
  3. Bila handler butuh kerja async, ambil deferral dan selesaikan di
     thread latar; jangan pernah memblokir UI thread menunggu disk/DNS.
  4. Anggaran handler (TARGET): p95 waktu handler < 0,1 ms, dan total
     waktu handler per navigasi < 1% waktu load. Diukur di harness;
     melanggar = fitur filter itu tidak dirilis.
- Pola yang sama berlaku di Android `shouldInterceptRequest` dan
  WKWebView (yang memang tidak memberi intersep subresource umum — itu
  justru memaksa desain deklaratif yang benar).

### 5.2 Filtering deklaratif/native, bukan imperatif

Urutan pilihan untuk adblock/tracker blocking, dari tercepat:

1. **Ekstensi MV3 `declarativeNetRequest` (DNR)** yang berjalan di dalam
   mesin (Windows/CEF): aturan dievaluasi native di network service,
   tanpa membangunkan service worker per request. Inilah alasan MV3
   dirancang deklaratif. Ompong tidak perlu menulis adblock sendiri bila
   pengguna memasang uBlock Origin Lite dsb. — dan tidak boleh mengklaim
   kredit atas kecepatan ekstensi orang lain.
2. **Content blocker native platform**: `WKContentRuleList` (iOS/macOS),
   mekanisme tracking protection GeckoView (Android). Dikompilasi sekali,
   dievaluasi mesin.
3. **Daftar filter bawaan Ompong yang dikompilasi ke format deklaratif
   mesin** bila mesin mendukungnya; pembaruan daftar di latar, kompilasi
   inkremental, jangan kompilasi ulang 100 ribu aturan di UI thread saat
   start.
4. **Dilarang**: pencocokan daftar filter besar di Rust per request lewat
   callback host (§5.1), dan **dilarang** mem-proxy semua trafik lewat
   proses Ompong demi filtering.

Catatan jujur: DNR punya batas jumlah aturan dan tidak sekuat
`webRequest` blocking MV2 (alasan uBlock Origin penuh tidak setara di
MV3). Itu batas platform Chrome, bukan bug Ompong; tulis apa adanya.

### 5.3 DNS & DoH

- Default: **ikuti resolver sistem/OS** (termasuk DoH yang sudah diatur
  pengguna/organisasi). Tanpa VPN (keputusan Bos) dan dengan janji
  privasi, Ompong tidak boleh diam-diam mengarahkan DNS ke resolver
  pilihan Ompong — itu memindahkan kepercayaan dan bisa memperlambat
  (resolver jauh) atau merusak split-DNS intranet.
- Sediakan pilihan eksplisit di pengaturan: Sistem / DoH penyedia A/B /
  DoH kustom, dengan penjelasan siapa yang melihat query. Mode
  "otomatis/opportunistic" hanya bila mesin mendukungnya tanpa fallback
  berurutan yang menambah latensi.
- Prefetch DNS: hanya untuk host yang sangat mungkin dinavigasi
  (saran omnibox teratas yang sedang diketik, tautan yang di-hover/fokus),
  dibatasi jumlahnya, dan dimatikan di mode privat. Prefetch massal semua
  tautan halaman = kebocoran privasi + beban jaringan, bukan kecepatan.
- Ukur: waktu DNS p50/p95 per navigasi dingin di harness; TARGET tidak
  lebih buruk dari Edge/Chrome di mesin sama dengan resolver sama.

### 5.4 Cache HTTP: 100 MB itu bukan kebajikan

- Cache terlalu kecil → eviction terus-menerus → unduh ulang → terasa
  lambat dan boros kuota (H2). Cache terlalu besar → disk penuh, pemindaian
  antivirus, start lambat di HDD.
- TARGET awal (dituning dari data harness, bukan dari brosur):
  desktop: `min(1 GB, 5% ruang kosong)` dengan lantai 256 MB bila disk
  mengizinkan; perangkat disk kecil/Android: 128–256 MB. Beri pengguna
  penggeser dan tombol bersihkan per situs/profil.
- Biarkan mesin mengelola cache (validasi, partitioning per situs,
  kompresi). Jangan menulis cache HTTP sendiri di Rust.
- **Cache partitioning** per situs tingkat atas adalah fitur privasi
  Chromium modern; jangan dimatikan demi hit ratio. Kecepatan yang
  dibeli dengan kebocoran lintas situs bukan kecepatan yang sah.
- Ukur hit ratio dan byte jaringan kunjungan ulang; klaim "cepat" wajib
  menyertakan kondisi cache (dingin/hangat) — lihat §9.

### 5.5 HTTP/3/QUIC, koneksi, preconnect

- Biarkan mesin menegosiasikan HTTP/2/HTTP/3; pastikan QUIC tidak
  dimatikan oleh flag shell. Di jaringan yang memblokir UDP, fallback
  mesin ke TCP harus cepat — uji di jaringan Bos, bukan hanya lab (H7).
- Connection coalescing, TLS session resumption, 0-RTT: milik mesin;
  tugas Ompong hanya tidak merusaknya (mis. jangan memaksa profil/
  environment baru per tab sehingga pool koneksi terfragmentasi, §2).
- Preconnect: hanya sinyal kuat (omnibox sedang diketik menuju satu
  host, tab yang akan dipulihkan karena pengguna mengkliknya), maksimal
  segelintir koneksi, tidak di mode privat, dan hormati Data Saver/
  koneksi metered. Preconnect spekulatif massal membuang baterai/kuota
  dan membocorkan minat pengguna ke host yang belum dikunjungi.
- Prerender/prefetch halaman: default **mati** kecuali sinyal sangat
  kuat dan perangkat tidak metered; di Android kelas G88 dan kuota
  Indonesia, prerender agresif adalah anti-fitur. Bila diaktifkan,
  wajib ada anggaran byte spekulatif per sesi yang dilaporkan ke pengguna.

### 5.6 GPU & rendering

- Default GPU akselerasi **nyala**; raster perangkat lunak membuat scroll
  dan video terasa "lag jaringan" padahal jaringan sudah selesai (H8).
- Deteksi GPU bermasalah → fallback per-perangkat yang dicatat, bukan
  mematikan GPU untuk semua orang.
- Batasi permukaan offscreen: tab latar tidak perlu raster penuh;
  thumbnail tab dibuat sekali saat tab ditinggalkan (ukuran kecil,
  terkompresi), bukan render berkala.
- Video: gunakan decode perangkat keras mesin; jangan menyisipkan
  pipeline media sendiri.

### 5.7 Yang tidak dilakukan demi "kecepatan"

- Tidak ada proxy/turbo server Ompong (itu VPN-ish, biaya server, risiko
  privasi, dan Bos menolak VPN bawaan).
- Tidak ada injeksi script ke semua halaman untuk "optimasi" (memecah
  situs, menambah CPU per halaman, risiko keamanan).
- Tidak ada pemblokiran resource secara membabi buta (font/gambar) sebagai
  default; mode hemat data eksplisit boleh, dengan label jujur.

---

## 6. Tab Governor: suspend, discard, lazy restore

Istilah harus tepat (mengikuti Page Lifecycle Chromium):

- **Hidden**: tab latar; timer di-throttle mesin.
- **Frozen/suspended**: JS/timer berhenti, halaman tetap di memori;
  kembali = instan, keadaan utuh.
- **Discarded**: renderer dibuang; tab tinggal metadata; kembali =
  reload (keadaan JS hilang, scroll/formulir hanya pulih bila disimpan).
- **Lazy restore**: saat sesi dipulihkan, tab dibuat sebagai metadata
  saja; renderer baru lahir saat tab pertama kali dipilih.

Kebijakan TARGET (awal; angka final dari §9 + uji rasa di perangkat Bos):

1. Tab aktif + tab yang baru ditinggalkan (< 2 menit) tidak disentuh.
2. Tab latar > 5 menit: freeze bila mesin mendukung; media yang sedang
   diputar, panggilan WebRTC, unduhan aktif, formulir terisi sebagian,
   tab terpaku (pinned), dan situs dalam daftar "selalu aktif" pengguna
   **tidak** di-freeze/discard otomatis.
3. Discard berdasarkan **tekanan memori dan cap renderer** (§3), bukan
   timer buta 30 detik untuk semua tab. Timer 30 detik (pola Madify
   menurut brief) menghemat RAM di kertas tetapi menghukum pengguna yang
   berpindah-pindah tab untuk membandingkan — persis pola kerja nyata.
   Urutan discard: tab latar terlama tidak dilihat × terberat (PSS
   renderer), dengan perlindungan poin 2.
4. Mode hemat ekstrem (pilihan pengguna, bukan default): discard setelah
   1 menit / cap renderer lebih kecil, dengan label jujur bahwa kembali
   ke tab berarti reload.
5. Metadata tab tertidur disimpan ringkas: URL, judul, favicon (cache
   bersama, bukan salinan per tab), scroll Y, riwayat navigasi tab
   (terbatas, mis. 20 entri), keadaan formulir hanya bila aman & perlu.
   TARGET ≤ 8 KB metadata per tab tertidur di RAM shell (di luar favicon
   bersama); 500 tab ≈ ≤ 4 MB metadata — inilah satu-satunya arti sah
   "500 tab ringan".
6. Restore sesi: buat semua tab sebagai metadata (< 1 detik untuk 500
   tab, TARGET), muat hanya tab aktif terakhir; tab lain lazy. Dilarang
   "restore = muat 500 halaman bersamaan" (badai jaringan/CPU).
7. Indikator visual jujur: tab tertidur/terbuang ditandai redup/ikon;
   pengguna bisa "bangunkan", "selalu aktifkan situs ini", dan melihat
   perkiraan RAM per tab (dari PSS renderer bila mesin menyediakannya).
8. Crash renderer ≠ crash browser: tab menampilkan halaman pulih;
   sesi tidak hilang.

Di mesin yang tidak memberi API discard/freeze sehalus Chromium
(WKWebView/GeckoView), governor diterjemahkan ke mekanisme terdekat
(melepas webview/sesi, menyimpan state) dan batasnya ditulis jujur
per OS — jangan mengklaim paritas perilaku.

---

## 7. Anggaran proses ekstensi

Ekstensi adalah penyebab RAM/CPU/lag yang paling sering disalahkan ke
browser. Ompong wajib menganggarkannya, bukan sekadar mengizinkannya.

1. **Inventaris & atribusi**: tampilkan per ekstensi — proses/service
   worker hidup atau tidur, perkiraan RAM (PSS), waktu CPU sejak start,
   jumlah content script yang disuntikkan, ukuran rule set DNR.
   Tanpa atribusi, pengguna tidak bisa tahu ekstensi mana yang berat.
2. **Service worker MV3** memang dirancang tidur saat idle; jangan
   menahannya bangun (keep-alive) demi respons instan. Ekstensi yang
   bangun terlalu sering ditandai di UI ("sering aktif di latar").
3. **Anggaran lunak dengan peringatan, bukan pembunuhan diam-diam**:
   TARGET awal desktop — total PSS ekstensi > 300 MB atau satu ekstensi
   > 150 MB memicu saran nonaktifkan; di Android/iOS (bila berlaku)
   ambang jauh lebih kecil. Membunuh ekstensi tanpa memberi tahu merusak
   kepercayaan dan fungsi (mis. password manager).
4. **Popup/options** hanya dimuat saat dibuka, dibuang saat ditutup;
   tidak ada halaman ekstensi yang tinggal hidup demi badge. Badge
   diperbarui lewat API, bukan dengan menjaga popup tetap hidup.
5. **Pemasangan dari Chrome Web Store**: alur unduh `.crx`, verifikasi
   tanda tangan/ID, ekstrak unpacked, pasang via API mesin, catat sumber
   & versi, perbarui berkala. **BELUM TERBUKTI** untuk WebView2:
   apakah seluruh alur CWS (termasuk update dan ekstensi yang mengandalkan
   API chrome.* tertentu) bekerja tanpa celah; spike S2 wajib membuktikan
   per ekstensi populer, dan UI harus menyebut ekstensi yang tidak
   kompatibel **sebelum** pengguna menyalahkan Ompong.
6. **Izin**: tampilkan izin ekstensi dalam Bahasa Indonesia yang jelas
   sebelum pasang; ekstensi dengan akses "semua situs" ditandai.
   Keamanan/privasi tingkat tinggi (permintaan Bos) tidak kompatibel
   dengan memasang ekstensi diam-diam.
7. Mode privat: ekstensi mati secara default, opt-in per ekstensi.

---

## 8. Anggaran RAM & disk terukur vs Madify

### 8.1 Cara membaca angka (anti AI Slop)

- Semua angka Ompong = **TARGET** yang wajib dibuktikan §9. Angka Madify =
  **BELUM TERBUKTI** (dari brief Bos; installer ±1,5 MB, cache 100 MB).
- RAM diukur sebagai **PSS/USS total semua proses** browser (shell +
  browser + renderer + GPU + network + ekstensi), bukan Working Set satu
  proses dan bukan angka Task Manager yang menjumlahkan halaman bersama
  berulang kali. Di Windows gunakan pengukuran PSS setara (mis. lewat
  alat ukur proses yang menghitung private + proporsi shared).
- Skenario tab memakai campuran situs tetap (§9): bukan 500 tab
  `about:blank` (itu penipuan benchmark klasik). Tab "hidup" = renderer
  ada; tab "tertidur" = discarded/lazy metadata.
- Installer kecil ≠ terpasang kecil ≠ profil kecil. Tiga angka dilaporkan
  terpisah, termasuk runtime bersama yang dipinjam dari OS.

### 8.2 Disk (TARGET)

| Komponen | Windows WebView2 | macOS CEF | Linux CEF | Android Chromium/GeckoView | iOS WKWebView |
|---|---|---|---|---|---|
| Installer/unduhan Ompong | ≤ 5 MB (TARGET; Madify diklaim ±1,5 MB — belum terverifikasi) | ≤ 15 MB | 120–250 MB (perkiraan, BELUM TERBUKTI) | APK/AAB +40–90 MB per ABI di atas shell (perkiraan) | ≤ 20 MB |
| Terpasang (tanpa profil) | ≤ 15 MB + runtime WebView2 bersama milik OS (ratusan MB, tidak dihitung sebagai milik Ompong tetapi wajib disebut) | ≤ 30 MB + WebKit sistem | 300–600 MB terpasang (perkiraan) | Sesuai APK + data mesin | ≤ 40 MB + WebKit sistem |
| Profil awal (kosong) | ≤ 20 MB | ≤ 20 MB | ≤ 30 MB | ≤ 30 MB | ≤ 20 MB |
| Cache HTTP (cap) | §5.4: s.d. 1 GB adaptif | adaptif sistem/mesin | s.d. 1 GB adaptif | 128–256 MB | adaptif |
| Per tab tertidur (disk sesi) | ≤ 4 KB metadata + favicon bersama | sama | sama | sama | sama |

Kejujuran wajib di halaman unduhan Windows: "Installer kecil karena
memakai Microsoft Edge WebView2 Runtime yang sudah ada di Windows;
bila runtime belum ada, installer akan mengunduhnya (±ratusan MB)."
Tanpa kalimat itu, membandingkan 1,5 MB vs installer Chrome adalah
perbandingan tidak setara.

### 8.3 RAM desktop Windows (TARGET, mesin uji §9, tanpa ekstensi kecuali disebut)

Asumsi campuran tab: 1 tab aktif situs berat (mis. YouTube/Docs kelas),
tab latar campuran berita/media sosial/dokumen; governor §6 aktif;
cap renderer hidup 12.

| Skenario | Komposisi | TARGET PSS total Ompong | Catatan vs Madify |
|---|---|---|---|
| Idle (0 tab, jendela terbuka, NTP) | Shell + browser + GPU + network | ≤ 180 MB | Madify belum diukur; klaim "lebih ringan" hanya sah bila harness menunjukkan PSS idle Ompong < Madify di kondisi sama |
| 1 tab | 1 hidup | ≤ 350 MB (situs berat bisa melebihi karena isi halaman; laporkan per situs) | Bandingkan situs sama, cache sama |
| 10 tab | 10 hidup (di bawah cap) | ≤ 900 MB | Didominasi renderer situs, bukan shell; selisih antar-browser kecil — jangan klaim besar |
| 50 tab | ≤12 hidup, ≥38 tertidur | ≤ 1,2 GB | Di sinilah governor membuktikan diri; tanpa discard, 50 hidup bisa 2–4 GB |
| 100 tab | ≤12 hidup, ≥88 tertidur | ≤ 1,3 GB | Tambahan 50 tab tertidur ≤ 50 MB (metadata+favicon) |
| 500 tab | ≤12 hidup, ≥488 tertidur | ≤ 1,5 GB; metadata tab ≤ 4 MB | "500 tab" = 500 terbuka, bukan 500 hidup. 500 hidup tidak dijanjikan siapa pun secara jujur |
| + 5 ekstensi populer | uBlock Origin Lite, password manager, Dark Reader, dsb. | Tambahan ≤ 250 MB PSS, dilaporkan per ekstensi | Ekstensi sama dipasang di pembanding |

TARGET shell saja (proses Ompong tanpa mesin): ≤ 30 MB PSS idle,
≤ 60 MB dengan 500 metadata tab. Di sinilah Rust+Win32 native membuktikan
diri melawan shell Electron/web — dan satu-satunya tempat selisih besar
yang jujur bisa diklaim di Windows, karena mesinnya sama dengan Madify.

### 8.4 RAM mobile (TARGET)

| Skenario | Android GeckoView (G88) | Android WebView | iOS WKWebView |
|---|---|---|---|
| Idle | ≤ 220 MB PSS | ≤ 150 MB | ≤ 150 MB (footprint) |
| 1 tab berat | ≤ 450 MB, tanpa LMK kill | ≤ 380 MB | sesuai batas jetsam perangkat |
| 10 tab | ≤4 hidup, sisanya tertidur; ≤ 600 MB | sama, ≤ 520 MB | ≤4 hidup |
| 50/100/500 tab | Metadata saja di atas cap; restore lazy; tidak OOM saat membuka daftar tab | sama | sama; daftar tab virtualisasi wajib |

Angka mobile adalah TARGET awal yang sangat mungkin perlu revisi setelah
spike di Tecno Spark 10 Pro Bos; yang tidak boleh direvisi diam-diam
adalah cara mengukurnya.

### 8.5 Apa arti "lebih ringan dari Madify" yang sah

Klaim hanya boleh diucapkan bila **semua** ini terpenuhi di harness §9:
PSS idle lebih rendah, PSS 50/100 tab (governor aktif di keduanya sesuai
default masing-masing) lebih rendah, waktu load p50/p95 tidak lebih buruk,
dan waktu pulih tab tertidur tidak lebih buruk secara material.
Menang RAM dengan kalah latensi (atau sebaliknya) harus dilaporkan
sebagai trade-off, bukan kemenangan.

---

## 9. Benchmark harness yang adil

Prinsip dari skill terpilih: baseline dulu, lingkungan identik, laporkan
varians, uji kebenaran setelah optimasi. Harness adalah produk internal
wajib, bukan skrip sekali pakai.

### 9.1 Pembanding & lingkungan

- Pembanding: **Madify** (versi dicatat), **Microsoft Edge** (mesin sama,
  patokan WebView2), **Chrome** (patokan ekstensi), dan di mobile
  Firefox/GeckoView & Safari seperlunya. Tanpa Edge sebagai kontrol,
  tidak bisa membedakan "WebView2 lambat" dari "shell Ompong lambat".
- Mesin tetap: satu PC Windows kelas menengah (spesifikasi dicatat:
  CPU/RAM/disk/GPU/driver/versi Windows/versi WebView2 Runtime) +
  Tecno Spark 10 Pro Bos untuk Android. Hasil dari VM tanpa GPU tidak
  boleh dipakai mengklaim performa GPU/scroll.
- Jaringan dua jalur:
  1. **Replay lokal deterministik** (korpus halaman terekam disajikan
     dari server lokal dengan latensi/bandwidth terkendali, mis. profil
     20 Mbps/40 ms dan 5 Mbps/100 ms): untuk perbandingan berulang yang
     adil tanpa kebisingan internet.
  2. **Live terbatas** (situs nyata, jam dicatat): untuk kewarasan,
     bukan untuk klaim presisi.
- Profil bersih per browser per putaran; cache dingin dan hangat
  dilaporkan terpisah; ekstensi: nol, lalu set 5 ekstensi yang sama.
- Urutan ABBA (Ompong–Madify–Madify–Ompong) untuk menetralkan drift
  termal/jaringan; jeda pendinginan; baterai colok untuk desktop,
  baterai >50% & mode daya dicatat untuk mobile.

### 9.2 Skenario

| ID | Skenario | Yang dibuktikan |
|---|---|---|
| B1 | Start dingin → jendela siap → NTP interaktif | Biaya shell+mesin |
| B2 | Start hangat (proses baru, cache OS hangat) | — |
| B3 | Load 10 situs korpus (ringan/berita/berat/video/docs), dingin & hangat | Latensi jaringan+render |
| B4 | Idle 5 menit (0/1 tab) | PSS idle, CPU latar, bangun berkala |
| B5 | Buka 10/50/100/500 tab campuran, tunggu governor bekerja | PSS vs jumlah tab, cap renderer |
| B6 | Berpindah antar 10 tab yang baru ditinggalkan | Waktu pulih freeze vs discard |
| B7 | Restore sesi 100/500 tab | Lazy restore, badai jaringan tidak terjadi |
| B8 | Scroll & input pada halaman berat; video 1080p | GPU, jank, decode |
| B9 | Set 5 ekstensi: pasang, idle, load situs | Anggaran ekstensi §7 |
| B10 | Unduh berkas besar + banyak unduhan kecil | Throughput, UI tidak membeku |
| B11 | Jaringan buruk: latensi tinggi, UDP/QUIC diblokir, DNS lambat | Fallback §5.3/§5.5 (reproduksi H6/H7) |
| B12 | Filter/adblock nyala vs mati | Biaya filtering; membuktikan §5.1/§5.2 (reproduksi H1) |

### 9.3 Metrik (selalu p50 & p95, bukan rata-rata saja)

- Waktu: start, TTFB, First Contentful Paint, Largest Contentful Paint,
  waktu interaktif, waktu pulih tab, waktu restore sesi.
- Memori: PSS/USS total & per kelompok proses, puncak & setelah governor,
  hard page fault, commit.
- CPU/energi: detik CPU per skenario, CPU idle latar, (mobile) drain
  baterai per jam browsing terstandar.
- Jaringan: byte terunduh, jumlah request, hit ratio cache, waktu DNS,
  protokol ternegosiasi (h2/h3), request spekulatif terbuang.
- Kelancaran: frame time p95 saat scroll, long task, input latency.
- Disk: installer, terpasang, profil setelah skenario, pertumbuhan cache.
- Kebenaran: halaman tampil benar (screenshot diff ambang), ekstensi
  berfungsi (ceklist per ekstensi), tidak ada tab hilang setelah crash/
  restore. Cepat tapi salah = gagal.

### 9.4 Pengulangan & statistik

- Minimal **10 putaran** per skenario per browser untuk metrik waktu
  (buang putaran pemanasan pertama, laporkan bahwa itu dilakukan);
  skenario 500 tab minimal 5 putaran karena biaya waktu.
- Laporkan median, p95, min–maks, dan jumlah putaran. Klaim "lebih
  cepat/ringan" hanya bila selisih median melebihi varians antar-putaran
  (uji sederhana: interval tidak tumpang tindih secara material) —
  selisih 2% di dalam kebisingan adalah "setara", tulis setara.
- Semua hasil mentah (JSON/CSV) + versi browser/mesin/OS + hash korpus
  disimpan per rilis; regresi >5% pada metrik kunci memblokir rilis
  sampai dijelaskan.
- Harness tidak mengklik/mengunduh dari situs pihak ketiga secara
  membabi buta; korpus replay adalah jalur utama, live seperlunya dan
  sopan (rate wajar, hormati ketentuan situs).

---

## 10. Risiko & spike wajib pembuktian

Spike = eksperimen kecil berjangka (hari, bukan bulan) dengan kriteria
lulus/gagal tertulis **sebelum** dikerjakan. Gagal spike = ubah janji/
arsitektur, bukan ubah kriteria diam-diam.

| ID | Spike | Kriteria lulus (TARGET) | Bila gagal |
|---|---|---|---|
| S1 | Shell Rust+Win32+WebView2 minimal: 1 jendela, tab, omnibox, navigasi korpus | PSS idle & 1 tab dalam anggaran §8.3; handler filter nol (tanpa intersep) | Shell tidak cukup tipis → perbaiki sebelum fitur |
| S2 | Matriks ekstensi WebView2: 15 ekstensi populer (adblock MV3, password manager, Dark Reader, terjemahan, dsb.) termasuk popup/options/badge/update dari CWS | ≥12 berfungsi penuh, sisanya terdaftar sebagai tidak kompatibel dengan alasan API | Janji ekstensi Windows dipersempit; pertimbangkan CEF untuk edisi ekstensi |
| S3 | Reproduksi lag: intersep semua request vs deklaratif vs tanpa filter (B12) | Biaya deklaratif <2% waktu load; intersep total terukur jauh lebih buruk (membuktikan H1 sebagai pola yang dihindari) | Desain filter ditinjau ulang |
| S4 | Governor: 100/500 tab campuran, discard/freeze/lazy restore | Anggaran §8.3 tercapai; restore 500 tab metadata <1 dtk; tidak ada badai jaringan | Cap/kebijakan §6 dituning; klaim tab dikecilkan |
| S5 | Cache sizing: 100 MB vs 256 MB vs 1 GB pada pola kunjungan ulang korpus | Dipilih ukuran dengan hit ratio & byte jaringan terbaik tanpa disk bengkak | Angka §5.4 direvisi dengan data |
| S6 | DNS/DoH & QUIC di jaringan Bos (termasuk UDP diblokir) | Tidak lebih buruk dari Edge di jaringan sama | Default resolver/protokol diubah |
| S7 | Linux/macOS: CEF Chrome-style minimal (ukuran terpasang, RAM idle/10 tab, ekstensi nyata, tampilan bersih, notarization macOS) | Anggaran disk/RAM dan matriks ekstensi awal lulus | Adapter CEF ditunda/dipersempit daripada dijanjikan salah |
| S8 | Android Chromium vs GeckoView di Tecno Spark 10 Pro: start, 10 tab, pasang ekstensi nyata, RAM | Anggaran §8.4; tidak LMK-kill pada skenario B5 versi mobile; pemenang adapter ditetapkan dari data | Janji ekstensi Android dipersempit atau target perangkat dinaikkan jujur; WebView saja bukan pengganti diam-diam |
| S9 | iOS WKWebView + konverter Safari Web Extension: subset ekstensi contoh, content blocker, userscript, tab governor, entitlement | Subset yang dijanjikan §1.5 bekerja; tidak ada klaim ekstensi Chrome apa adanya | Cakupan iOS dipersempit |
| S10 | Update & keamanan: alur update Ompong + mengikuti siklus mesin (CEF/GeckoView) | Rilis tambalan mesin bisa keluar ≤7 hari setelah upstream kritis | Jalur bundel mesin tidak dirilis ke publik |
| S11 | Login Google/OAuth di WebView2 & WKWebView | Alur browser sistem bekerja, pesan pengguna jelas | Fitur login tertentu dinyatakan terbatas |

Risiko utama di luar spike:

- **Beban patch Chromium/CEF/Gecko**: adapter Linux/macOS/Android membundel
  mesin, berarti komitmen bertahun-tahun pada siklus keamanan upstream.
  Ini risiko operasional terbesar dari keputusan prioritas ekstensi, dan
  gerbang S10 wajib lulus sebelum rilis publik adapter tersebut.
- **Ketergantungan WebView2 Runtime**: versi runtime di mesin pengguna
  bervariasi; fitur ekstensi/API baru tidak seragam. Tetapkan versi
  minimum, deteksi, dan jalur upgrade runtime yang sopan.
- **Kebijakan toko aplikasi** (Microsoft Store, App Store, Play):
  browser default, ekstensi, dan pemblokir konten punya aturan masing-
  masing; periksa sebelum menjanjikan distribusi.
- **Merek/identitas**: tampilan bersih "seperti Madify" berarti pola UX
  umum (tab di atas, omnibox ramping), bukan menyalin aset/logo/teks/
  tata letak khas Madify. Identitas Ompong dibangun sendiri.
- **Privasi**: tanpa VPN bukan berarti tanpa perlindungan; tetapi juga
  jangan mengklaim "keamanan/privasi tingkat tinggi" tanpa: sandbox
  mesin utuh, site isolation nyala, update cepat, izin ekstensi jelas,
  tanpa telemetri tersembunyi, dan audit keamanan sebelum rilis publik.
  Klaim privasi adalah klaim yang wajib dibuktikan, bukan slogan.

---

## 11. Keputusan yang dibutuhkan Bos (sebelum bangun)

1. **Linux/macOS**: adapter CEF Chrome-style sudah dipilih demi ekstensi;
   Bos perlu menyadari tukar tambahnya (disk ratusan MB, RAM di atas
   webview sistem) dan menyetujui gerbang spike S7 sebelum pengumuman.
2. **Prioritas Windows**: tetap WebView2 (ringan, ekstensi MV3 dengan UI
   host buatan Ompong) sebagai edisi utama? Rekomendasi: ya.
3. **Android**: Chromium atau GeckoView diputuskan spike S8 di HP Bos;
   WebView sistem saja tidak memenuhi target ekstensi.
4. **Anggaran tab**: setuju janji jujur "500 tab terbuka, yang hidup
   dibatasi governor" (§6/§8), bukan "500 tab hidup ringan"?
5. **Cache**: setuju cache adaptif sampai 1 GB (§5.4) mengalahkan angka
   brosur 100 MB bila data S5 membuktikan lebih cepat?

Tanpa keputusan 1–4, tim akan membangun janji yang saling bertentangan.

---

## 12. Sumber resmi yang dirujuk

Riset teks/web resmi saja; tidak ada kode pihak ketiga yang di-clone/
build/run untuk laporan ini.

- Microsoft Learn — WebView2: dukungan ekstensi
  (`AreBrowserExtensionsEnabled`, `AddBrowserExtension`, UI ekstensi yang
  hilang, `edge://extensions` tidak tersedia, autentikasi Google di
  webview tertanam):
  https://learn.microsoft.com/en-us/microsoft-edge/webview2/release-notes/sdk/1-0-2210-55?tabs=dotnetcsharp
  dan https://learn.microsoft.com/it-it/microsoft-edge/webview2/concepts/browser-features
- Microsoft Learn — `WebResourceRequested` terblokir sampai handler/
  deferral selesai, hanya untuk filter terdaftar:
  https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/winrt/microsoft_web_webview2_core/corewebview2?view=webview2-winrt-1.0.1072.54
- Apple Developer — menyiapkan app sebagai browser default iOS
  (entitlement, kriteria, mesin alternatif/BrowserEngineKit):
  https://developer.apple.com/documentation/xcode/preparing-your-app-to-be-the-default-browser
- CEF — arsitektur Alloy vs Chrome runtime:
  https://chromiumembedded.github.io/cef/architecture.html
- Chrome for Developers — Memory Saver & tab discarding:
  https://developer.chrome.com/blog/memory-and-energy-saver-mode
- Konteks Madify, perangkat uji, dan keputusan tanpa VPN: brief Bos
  (BELUM TERBUKTI untuk angka Madify; lihat §0/§8.1).

---

## 13. Ringkasan satu paragraf

Ompong yang jujur dan bisa menang adalah satu core Rust bersama dengan
engine adapter per OS demi ekstensi: WebView2 di Windows, CEF Chrome-style
di Linux/macOS, Chromium/GeckoView di Android hasil spike, dan WKWebView
plus konverter subset Safari di iOS — dengan filter deklaratif (bukan intersep
per-request), cache adaptif (bukan 100 MB demi brosur), DNS mengikuti
sistem, QUIC dibiarkan bekerja, GPU nyala, governor tab berbasis tekanan
memori (bukan tidur buta 30 detik), anggaran ekstensi yang terlihat
pengguna, dan harness benchmark ABBA melawan Madify+Edge yang membuktikan
setiap klaim "lebih ringan/cepat" sebelum diucapkan. Semua angka di
dokumen ini adalah TARGET sampai spike §10 dan harness §9 membuktikannya.
