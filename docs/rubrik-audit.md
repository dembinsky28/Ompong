# Rubrik Audit Fondasi Ompong Browser

**Auditor:** Seno Prasetyo, Divisi 04 Mutu dan Audit
**Status dokumen:** rubrik gerbang penerimaan fondasi. Dokumen ini bukan bukti bahwa Ompong Browser sudah ringan, cepat, aman, atau mendukung ekstensi.
**Perintah Bos yang menjadi acuan:** super ringan dan cepat, melebihi Madify yang dinilai Bos sangat lag secara jaringan; ekstensi apa pun dapat dipasang dan dikelola langsung seperti Chrome Web Store; tanpa VPN bawaan; Windows, Linux, macOS, Android, dan iOS; GitHub profesional; wajib dites.
**Identitas visual:** Celah Perisai, petrol/teal/tulang.
**Larangan kerja pada tahap ini:** tidak meng-clone, membangun, atau menjalankan kode pihak ketiga hanya untuk mengisi rubrik ini.


## 1. Prinsip vonis Seno

1. **Bukti mengalahkan niat.** Arsitektur yang terdengar ringan bukan bukti ringan. Mockup bukan bukti fungsi. Berhasil memasang satu ekstensi bukan bukti “ekstensi apa pun”.
2. **Detail kecil tetap cacat.** Logo buram pada 16 px, teks mockup tidak terbaca, izin ekstensi tidak dijelaskan, atau satu tab menggantung dapat menjadi alasan **TAHAN** walaupun skor keseluruhan tinggi.
3. **Tidak ada angka tanpa metode.** Setiap angka wajib disertai perangkat, OS, versi build, versi mesin render, profil, jumlah tab, halaman uji, keadaan cache, jaringan, jumlah pengulangan, median, p95, dan sebaran hasil.
4. **Tidak ada pengecualian diam-diam.** Runtime bersama, proses anak, GPU process, utility process, service worker ekstensi, cache, dan data profil harus dinyatakan masuk atau tidak masuk hitungan. Mengeluarkan komponen terbesar agar angka terlihat kecil adalah manipulasi.
5. **Klaim mengikuti tahap.** Fondasi yang baru berjalan di satu OS hanya boleh disebut fondasi satu OS. Belum ada rilis publik sebelum gerbang rilis lulus.
6. **Batas platform dinyatakan di depan.** Batasan iOS, Android, dan WebView2 bukan catatan kaki yang disembunyikan sesudah klaim besar.
7. **Kegagalan dicatat apa adanya.** Hasil gagal, tidak teruji, dan tidak dapat diuji adalah tiga keadaan berbeda. Ketiganya tidak boleh ditulis sebagai lulus.
8. **Perbaikan wajib diuji ulang.** Vonis berubah hanya sesudah build baru diuji dengan protokol yang sama atau lebih ketat, bukan sesudah penjelasan lisan.

### 1.1 Batas teknis yang wajib diakui sejak fondasi

| Platform / teknologi | Batas yang harus dinyatakan | Akibat audit |
|---|---|---|
| iOS dengan WKWebView/WebKit | Ekstensi Chrome dan Chrome Web Store tidak berjalan seperti di Chrome desktop. Ekstensi Safari adalah ekosistem dan format berbeda. | Dilarang menjanjikan ekstensi Chrome di iOS. Fitur pengganti, bila ada, diberi nama dan batasnya sendiri. |
| Android dengan WebView sistem | WebView Android tidak menyediakan dukungan ekstensi Chrome. | Dilarang menjanjikan ekstensi Chrome di Android berbasis WebView. Mesin lain harus dibuktikan tersendiri beserta biaya RAM, disk, dan pembaruannya. |
| Windows dengan WebView2 | WebView2 hanya untuk Windows dan bergantung pada runtime Microsoft Edge WebView2. Dukungan ekstensi tidak boleh diasumsikan sama dengan Chrome. | Ukur ukuran aplikasi dan runtime terpisah maupun gabungan. Buktikan API ekstensi satu per satu. |
| macOS/iOS dengan WKWebView | Mesinnya WebKit, bukan Chromium. Perilaku, API web, dan ekstensi berbeda. | Hasil uji Chromium tidak dapat dipindahkan sebagai bukti WebKit. |
| Linux dengan WebKitGTK atau Chromium | Ketersediaan, versi, sandbox, akselerasi, dan paket berbeda antar-distro. | Sebut distro dan versi yang benar-benar diuji; jangan menulis “Linux” tanpa cakupan. |
| CEF/Chromium penuh | Membawa mesin besar, banyak proses, disk dan RAM jauh lebih besar, serta kewajiban mengikuti pembaruan keamanan Chromium. | Klaim “super kecil” harus dibuktikan terhadap total paket dan seluruh proses; tidak boleh dibandingkan hanya dengan cangkang aplikasi WebView. |
| Tauri/cangkang ringan lain | Cangkang ringan tidak otomatis membuat halaman web, tab, atau ekstensi ringan. | Pisahkan biaya cangkang, mesin render, tab, dan ekstensi. |

Keputusan arsitektur belum dianggap benar hanya karena satu komponennya ringan. Yang diaudit adalah produk utuh yang dialami pengguna.

## 2. Tahap gerbang

| Tahap | Yang boleh diklaim bila lulus | Syarat minimum |
|---|---|---|
| 0 — Fondasi dokumen | “Rancangan dan rubrik fondasi selesai.” | Arsitektur, batas platform, model ancaman, protokol benchmark, dan matriks ekstensi tertulis. Belum boleh mengklaim performa. |
| 1 — Prototipe satu OS | “Prototipe berjalan pada OS dan versi yang disebut.” | Instalasi, navigasi, tab, unduhan, riwayat, pengaturan dasar, pemulihan crash, dan pengukuran awal terbukti. |
| 2 — Ekstensi desktop | “Ekstensi dalam matriks teruji dapat dipasang/dikelola pada OS yang disebut.” | Matriks ekstensi nyata, izin, pembaruan, penonaktifan, penghapusan, dan keamanan CRX lulus. |
| 3 — Multi-OS | “Tersedia untuk platform yang tercantum, dengan perbedaan fitur yang tercantum.” | Setiap OS lulus tes wajibnya sendiri; perbedaan ekstensi dan mesin dinyatakan. |
| 4 — Rilis publik | Klaim performa/privasi/keamanan sesuai bukti rilis. | Benchmark pembanding, audit keamanan, pembaruan, penandatanganan, dukungan, dan proses CVE berjalan. |

Melompat tahap dalam bahasa pemasaran adalah **P0: klaim menyesatkan**.

## 3. Protokol pengukuran umum

### 3.1 Lingkungan wajib dicatat

- Model perangkat, CPU, RAM, penyimpanan, GPU, resolusi, skala tampilan, dan sumber daya (listrik/baterai).
- Nama dan versi OS, arsitektur CPU, versi Ompong, commit, konfigurasi build, versi mesin render/runtime, dan kanal rilis.
- Profil bersih atau profil lama; jumlah ekstensi; sinkronisasi hidup/mati; pemblokir iklan hidup/mati; DNS; proksi; VPN sistem hidup/mati. Ompong sendiri tidak menyediakan VPN bawaan.
- Jaringan: jenis koneksi, lokasi pengujian, penyedia, latensi dasar, unduh/unggah terukur, dan waktu pengujian.
- Halaman uji: URL atau salinan lokal, ukuran, jumlah permintaan, dan apakah halaman berubah selama pengujian.
- Keadaan awal: dingin (proses dan cache OS belum hangat), hangat, cache browser kosong, cache browser terisi.
- Alat ukur dan versi alat; skrip pengukuran disimpan agar dapat diulang.

### 3.2 Aturan statistik

- Minimal **10 pengulangan** untuk startup dan muat halaman; minimal **5 pengulangan** untuk skenario tab banyak yang lama. Kurang dari itu hanya disebut pengamatan awal.
- Laporkan **median, p95, minimum, maksimum, dan simpangan/ rentang**. Dilarang hanya mengambil hasil tercepat.
- Urutan pembanding diselang-seling, misalnya Ompong–Madify–Madify–Ompong, agar perubahan jaringan dan panas perangkat tidak menguntungkan satu pihak.
- Buang hasil hanya bila penyebab teknis tercatat, misalnya koneksi putus. Hasil lambat bukan alasan pembuangan.
- Data mentah disimpan dalam CSV/JSON beserta skrip dan konfigurasi. Grafik tanpa data mentah tidak cukup.
- Semua ambang di bawah adalah **gerbang fondasi awal**, bukan janji pemasaran. Bila arsitektur terpilih secara fisik tidak dapat memenuhinya, tim harus mengubah arsitektur atau meminta Bos mengubah target; auditor tidak menurunkan ambang diam-diam.

### 3.3 Kelas perangkat

| Kelas | Contoh cakupan audit | Catatan |
|---|---|---|
| Desktop rendah | CPU 4 inti kelas lama/setara, RAM 8 GB, SSD SATA | Kelas penentu klaim ringan. |
| Desktop umum | CPU modern, RAM 16 GB, NVMe | Kelas pembanding harian. |
| Android rendah/menengah | RAM 4–6 GB | Wajib termasuk perangkat uji Bos bila tersedia; jangan hanya emulator. |
| iPhone/iPad | Satu perangkat generasi lama yang masih didukung dan satu yang lebih baru, bila tersedia | Simulator tidak menggantikan perangkat untuk RAM, panas, dan jaringan. |
| macOS | Apple silicon; Intel hanya bila memang didukung | Nyatakan arsitektur yang didukung. |

Nama model persis dicatat pada laporan uji, bukan ditebak di rubrik ini.

## 4. Gerbang terukur

### 4.1 RAM

Ukur total memori seluruh pohon proses Ompong: proses utama, renderer, GPU, jaringan, utility, ekstensi, dan service worker. Pada Windows gunakan ukuran yang konsisten dan jelaskan apakah memakai working set/private bytes; pada Linux jelaskan RSS/PSS; pada macOS jelaskan footprint; pada Android gunakan PSS total; pada iOS gunakan footprint dan kejadian tekanan memori. RSS yang menjumlahkan halaman bersama berulang kali harus diberi peringatan.

| Skenario | Gerbang fondasi desktop | Gerbang fondasi Android/iOS | Cara membuktikan |
|---|---:|---:|---|
| Baru dibuka, 1 tab kosong/`about:blank`, diam 60 detik | Median ≤ 180 MB untuk jalur WebView sistem; ≤ 350 MB untuk Chromium penuh | Median ≤ 150 MB | Profil bersih, tanpa ekstensi, tanpa sinkronisasi; catat seluruh proses. |
| 1 tab halaman artikel lokal tetap, selesai muat, diam 60 detik | Median ≤ 300 MB WebView; ≤ 500 MB Chromium penuh | Median ≤ 250 MB | Halaman lokal yang sama untuk semua pembanding. |
| 10 tab halaman campuran, semua pernah dibuka | Median ≤ 900 MB WebView; ≤ 1.400 MB Chromium penuh | Median ≤ 700 MB | Daftar 10 halaman tetap; tunggu muat selesai; ukur sesudah 60 detik. |
| 50 tab, hanya 5 aktif, sisanya ditidurkan/dibuang dari memori | Median ≤ 1.200 MB dan tidak tumbuh terus selama 10 menit | Bila fitur tab banyak ditawarkan: median ≤ 900 MB dan tidak dibunuh sistem | Buktikan tab tidur benar-benar melepas renderer, bukan hanya disembunyikan. |
| 100 tab ditidurkan, 5 aktif | Median ≤ 1.500 MB; membuka tab tidur tidak membuat UI membeku > 1 detik | Hanya bila diklaim; wajib uji perangkat nyata | Ukur waktu bangun tab dan kehilangan isian formulir/posisi gulir. |
| Kebocoran | Sesudah 30 menit buka-tutup tab dan navigasi berulang, RAM diam kembali dalam ±15% dari awal skenario | Sama | Grafik waktu, bukan satu tangkapan layar Task Manager. |
| Tekanan memori | Tidak crash; tab latar dibuang secara terkendali; tab aktif dan data isian yang belum terkirim diberi perlindungan wajar | Tidak crash berulang; pemulihan sesi utuh | Uji bersama aplikasi berat lain dan batas memori buatan. |

**Tahan otomatis:** hanya melaporkan proses utama; menyembunyikan renderer; menyebut tab “tidur” padahal halamannya tetap hidup; RAM naik tanpa batas; satu tab kosong saja sudah melewati gerbang tanpa penjelasan arsitektur yang diterima Bos.

### 4.2 Disk

| Komponen | Gerbang fondasi | Kewajiban laporan |
|---|---:|---|
| Penginstal desktop jalur WebView sistem | ≤ 40 MB | Ukuran berkas penginstal persis dalam byte dan MB. |
| Terpasang desktop jalur WebView sistem, tanpa runtime bersama | ≤ 120 MB | Sebut runtime yang diasumsikan sudah ada dan ukuran runtime bila harus dipasang. |
| Penginstal/terpasang Chromium penuh | Target awal ≤ 250 MB penginstal dan ≤ 600 MB terpasang | Bila melewati, klaim “super kecil” ditahan sampai ada perbandingan total yang jujur dan keputusan Bos. |
| Android APK/AAB unduhan dan terpasang | Unduhan ≤ 40 MB untuk jalur WebView; terpasang awal ≤ 120 MB | Pisahkan ukuran per ABI dan data sesudah pemakaian. |
| iOS aplikasi terpasang | ≤ 120 MB untuk jalur WebKit | Pisahkan ukuran unduhan App Store dan ukuran terpasang. |
| Profil bersih | ≤ 30 MB sesudah buka pertama dan tutup bersih | Rinci basis data, cache, log, dan berkas bawaan. |
| Pertumbuhan cache | Batas cache dapat diatur; pembersihan benar-benar mengembalikan ruang | Uji cache penuh, hapus data situs, dan hapus seluruh data. |
| Sisa sesudah copot pasang | Tidak meninggalkan proses, layanan, ekstensi, atau berkas besar tanpa persetujuan | Data pengguna yang dipertahankan harus ditanyakan/dinyatakan. |

Disk runtime bersama tidak boleh dihitung nol dalam perbandingan total. Laporan wajib menampilkan dua angka: **ukuran Ompong sendiri** dan **total yang harus ada di perangkat**.

### 4.3 Startup dan respons UI

| Skenario | Gerbang fondasi | Definisi selesai |
|---|---:|---|
| Start dingin desktop ke jendela terlihat | Median ≤ 800 ms; p95 ≤ 1.200 ms | Dari klik/ikon sampai jendela benar-benar tergambar, bukan proses baru lahir. |
| Start dingin ke dapat mengetik di bilah alamat | Median ≤ 1.200 ms; p95 ≤ 1.800 ms | Kursor menerima ketikan dan saran tidak membekukan UI. |
| Start hangat ke dapat mengetik | Median ≤ 500 ms; p95 ≤ 800 ms | Proses sebelumnya sudah ditutup bersih, cache OS hangat. |
| Pulihkan sesi 10 tab tidur | Jendela interaktif ≤ 1.500 ms median | Tab latar tidak boleh menahan jendela utama. |
| Buka tab baru | Median ≤ 150 ms sampai tab dapat dipakai | Termasuk halaman tab baru, bukan tab kosong tanpa gambar. |
| Tutup tab aktif dan fokus berpindah | Median ≤ 150 ms | Tidak ada kedipan putih berkepanjangan atau fokus hilang. |
| Ketik, gulir, dan pindah tab saat halaman berat memuat | Tidak ada bekukan UI > 200 ms pada p95 interaksi | Rekam jejak performa; tangkapan layar saja tidak cukup. |
| Android/iOS start dingin ke interaktif | Median ≤ 1.500 ms pada perangkat kelas uji | Ukur dari sentuhan ikon sampai bilah alamat dapat dipakai. |

Layar splash yang menutupi kelambatan tidak dihitung sebagai interaktif.

### 4.4 Jaringan dan kecepatan halaman

Keluhan Bos terhadap Madify adalah lag jaringan. Audit harus memisahkan **jaringan pengguna**, **DNS/TLS**, **server tujuan**, dan **biaya browser**. Browser tidak dapat membuat server lambat menjadi cepat, tetapi browser juga tidak boleh menambah antrean, permintaan telemetri, DNS buruk, cache rusak, atau render yang menahan halaman.

| Aspek | Gerbang fondasi | Metode |
|---|---|---|
| Permintaan tak diminta saat buka pertama | 0 permintaan telemetri/iklan/analitik; permintaan pembaruan hanya yang dinyatakan dan dapat dimatikan sesuai kebijakan | Rekam seluruh host tujuan pada profil bersih selama 5 menit diam. |
| Overhead muat halaman lokal | Median waktu selesai tidak lebih buruk dari pembanding terbaik +10% | Server lokal tetap, halaman tetap, cache kosong dan cache hangat dipisah. |
| Halaman web nyata | Median dan p95 metrik muat utama tidak lebih buruk dari Madify pada protokol adil; target unggul hanya diklaim bila selisih melampaui varians | Korpus halaman tetap, urutan selang-seling, jaringan sama. |
| DNS | Tidak ada resolusi berulang yang tidak perlu; kegagalan DNS tampil cepat dan jelas | Uji host valid, host tidak ada, DNS lambat, dan DNS aman bila ditawarkan. |
| TLS | Jabat tangan tidak diulang tanpa alasan; sertifikat salah ditolak dengan peringatan jelas | Uji sertifikat kedaluwarsa, nama tidak cocok, dan rantai tidak tepercaya. |
| Cache | Muat ulang memakai cache sesuai header; tombol muat ulang keras benar-benar melewati cache | Server uji dengan header terkendali dan pencatatan permintaan. |
| Koneksi bersamaan | Banyak tab tidak saling mengunci; unduhan besar tidak membuat navigasi berhenti | 10 tab + 1 unduhan besar; ukur respons tab aktif. |
| Jaringan buruk | Pada latensi 300 ms dan kehilangan paket 2%, UI tetap responsif, progres jelas, dan batal/muat ulang bekerja | Pembatas jaringan tercatat; jangan menyalahkan pengguna. |
| Offline/putus di tengah | Pesan kesalahan spesifik, isian tidak hilang tanpa peringatan, pemulihan otomatis wajar | Putuskan jaringan saat muat, unduh, dan kirim formulir. |
| Pra-muat/praduga | Tidak membuang data seluler atau membocorkan kunjungan ke pihak ketiga tanpa persetujuan | Periksa permintaan sebelum pengguna menekan Enter/tautan. |

Metrik halaman yang dicatat: waktu sampai byte pertama, DOMContentLoaded, load, Largest Contentful Paint bila tersedia, jumlah permintaan, byte diterima, dan waktu interaktif yang didefinisikan secara konsisten. Skor Lighthouse saja tidak menggantikan pengukuran browser utuh.

### 4.5 Tab banyak

- 10, 50, dan 100 tab dapat dibuka tanpa UI membeku berkepanjangan.
- Tab tidur ditandai jelas; pengguna tahu tab mana yang akan dimuat ulang.
- Audio, video, unduhan, dan formulir yang belum terkirim tidak dibuang diam-diam.
- Pencarian tab, pin tab, grup tab bila ditawarkan, dan pemulihan sesi bekerja pada jumlah tab besar.
- Satu tab crash tidak menjatuhkan seluruh browser; halaman crash memberi jalan muat ulang dan laporan yang tidak membocorkan isi halaman.
- Judul/favicon tab tidak tertukar sesudah tidur, bangun, pindah jendela, atau pulihkan sesi.

### 4.6 Privasi

| Area | Gerbang |
|---|---|
| Telemetri | Mati secara bawaan atau tidak ada. Bila kelak ada, opt-in terpisah, daftar data persis, tujuan, retensi, dan cara menghapus diterbitkan sebelum diaktifkan. |
| Akun/sinkronisasi | Tidak wajib untuk memakai browser. Data yang disinkronkan, enkripsi, dan pihak yang dapat membaca dinyatakan. |
| Riwayat, cookie, cache | Pengguna dapat melihat dan menghapus per rentang waktu/per situs; penghapusan terbukti dari penyimpanan, bukan hanya daftar UI hilang. |
| Mode privat | Tidak menulis riwayat/cookie/cache persisten; ekstensi di mode privat mati secara bawaan dan hanya hidup dengan izin per ekstensi. |
| Pelacak/iklan | Hanya diklaim bila daftar aturan, sumber, pembaruan, dan pengecualian situs dapat diperiksa. Pemblokiran tidak boleh merusak halaman tanpa jalan mematikan per situs. |
| Sidik jari | Tidak menambah pengenal unik. Klaim anti-sidik-jari wajib diuji dengan permukaan API yang disebut; jangan menjanjikan anonimitas. |
| Izin situs | Kamera, mikrofon, lokasi, notifikasi, clipboard, dan unduhan otomatis meminta izin, dapat dicabut, dan statusnya terlihat. |
| DNS aman/proksi | Pengaturan terlihat, kegagalan tidak diam-diam jatuh ke jalur lain yang lebih lemah, dan tidak disebut VPN. |
| Log | Log tidak memuat kata sandi, token, isi formulir, atau URL privat lengkap secara bawaan. |
| Crash report | Isi laporan dapat dilihat sebelum dikirim; pengiriman memerlukan persetujuan kecuali kebijakan yang disetujui Bos dinyatakan sangat jelas. |

### 4.7 Keamanan inti

| Area | Gerbang |
|---|---|
| Mesin render | Versi dan tanggal rilis dicatat; selisih dari rilis keamanan hulu tidak lebih dari 14 hari pada rilis publik, atau rilis ditahan/diberi peringatan. Fondasi wajib punya rencana pemilik pembaruan. |
| Sandbox | Renderer dan ekstensi berjalan dengan hak seminimal mungkin; mematikan sandbox demi kemudahan adalah P0. |
| Isolasi situs | Bila memakai Chromium, status site isolation dan proses per situs dibuktikan. Bila memakai WebView, batas isolasi dinyatakan, tidak disamakan dengan Chrome. |
| Pembaruan aplikasi | Bertanda tangan, diverifikasi sebelum pasang, gagal aman, dan dapat kembali ke versi sehat. Kanal stabil/beta tidak tercampur. |
| Unduhan | Nama berkas berbahaya, berkas ganda, unduhan otomatis, dan berkas eksekutabel ditangani dengan peringatan yang tepat; tidak menjalankan berkas otomatis. |
| TLS/sertifikat | Tidak ada jalan pintas “tetap lanjut” yang tersembunyi untuk kesalahan berat; pengecualian per situs dapat dicabut. |
| Kata sandi/autofill | Penyimpanan terenkripsi oleh fasilitas OS atau kunci yang jelas; tidak ada kata sandi teks polos di profil/log. Klaim pengelola kata sandi memerlukan audit tersendiri. |
| Skema URL | `file:`, skema aplikasi lain, dan tautan dari aplikasi luar tidak memberi akses berkas atau perintah tanpa persetujuan. |
| Clipboard/drag-drop | Situs dan ekstensi tidak membaca clipboard tanpa izin/gestur yang sesuai. |
| Dependensi | Inventaris dependensi, pemindaian CVE, dan batas waktu perbaikan: kritis 7 hari, tinggi 14 hari, sedang 30 hari sejak perbaikan tersedia, kecuali mitigasi tertulis. |
| Rahasia | Tidak ada kunci API, token, sertifikat privat, atau kata sandi di repo, paket, log, dan tangkapan layar. |
| Masukan berbahaya | URL sangat panjang, judul tab Unicode/RTL, favicon rusak, berkas unduhan aneh, dan manifest ekstensi rusak tidak menyebabkan crash atau penipuan tampilan. |


## 5. Daftar klaim terlarang

Klaim berikut dilarang di README, situs, mockup, laporan, dan ucapan penyerahan sampai bukti spesifiknya lulus. Pelanggaran satu klaim besar adalah **TAHAN**, walaupun aplikasinya berjalan.

1. “Ekstensi apa pun langsung bisa dipasang” sebelum matriks ekstensi nyata dan batas API lulus.
2. “Semua ekstensi Chrome Web Store kompatibel 100%.”
3. “Ekstensi Chrome berjalan di iOS” atau “di Android” bila jalurnya WKWebView/WebView sistem.
4. “Lebih ringan/cepat dari Madify” tanpa benchmark adil pada perangkat, OS, versi, dan jaringan yang sama.
5. “Super ringan”, “RAM sangat kecil”, atau “disk sangat kecil” tanpa angka total dan metode.
6. Menghitung hanya proses utama atau mengeluarkan runtime, renderer, GPU, ekstensi, cache, dan profil dari angka tanpa pengungkapan.
7. “Tab sangat banyak tanpa lag” tanpa uji 50/100 tab, tab tidur, dan tekanan memori.
8. “Jaringan lebih cepat” seolah browser mempercepat ISP/server, padahal yang diukur hanya cache atau halaman berbeda.
9. “Aman”, “privasi tingkat tinggi”, “anti-lacak”, “anonim”, atau “tidak bisa dilacak” sebagai janji mutlak.
10. Menyebut DNS aman, proksi, pemblokir iklan, atau mode privat sebagai VPN. Bos juga menetapkan VPN bawaan tidak perlu; jangan menambahkannya diam-diam.
11. “Tanpa telemetri” bila masih ada analitik, crash report otomatis, pemeriksaan lisensi, atau permintaan pihak ketiga yang tidak diungkap.
12. “Setara Chrome” hanya karena memakai Chromium/WebView2 atau dapat membuka halaman yang sama.
13. “Berjalan di Windows/Linux/macOS/Android/iOS” bila baru mockup, emulator, atau satu varian OS yang diuji.
14. “Linux” tanpa distro/versi; “macOS” tanpa arsitektur; “Android” tanpa rentang versi dan perangkat.
15. “Sudah dites” untuk pengujian yang hanya berupa membuka aplikasi, tangkapan layar, atau uji tiruan.
16. “Lulus audit” bila Seno belum memberi vonis tertulis untuk build dan cakupan yang sama.
17. “Open source” sebelum lisensi dipilih dan kode yang dijanjikan benar-benar tersedia. Repo publik berisi README saja belum membuktikan produk open source yang dapat dibangun.
18. “Siap rilis/produksi” sebelum penandatanganan, pembaruan, pemulihan, dukungan, dan proses CVE terbukti.
19. Angka unduhan, pengguna, bintang, testimoni, atau logo pihak lain yang dibuat-buat.
20. Tangkapan layar/mockup yang menampilkan fitur, ekstensi, kecepatan, atau angka yang belum ada, tanpa label konsep yang jelas.
21. Nama, logo, teks, atau tampilan Madify/Chrome yang disalin sehingga menimbulkan kesan afiliasi. Perbandingan faktual harus menyebut merek secara wajar dan tidak memakai logo mereka sebagai hiasan.
22. “Gratis selamanya” atau janji bisnis lain yang belum diputuskan Bos.
23. “AI-powered” bila tidak ada fungsi AI nyata yang dijelaskan; jangan memakai label AI sebagai hiasan.
24. “Ringan karena Rust/Tauri/WebView” tanpa pengukuran produk utuh. Bahasa dan cangkang bukan bukti hasil akhir.

Bahasa pengganti yang jujur, contohnya: “Fondasi desktop sedang diuji pada Windows 11; 18 dari 24 ekstensi matriks lulus; iOS tidak mendukung ekstensi Chrome.”

## 6. Tes wajib per OS

Setiap OS mempunyai laporan sendiri. Lulus di Windows tidak menular ke Linux, macOS, Android, atau iOS.

### 6.1 Tes bersama semua platform

- Pasang bersih, buka pertama, tutup, buka lagi, copot pasang, dan pasang ulang.
- Perbarui dari versi sebelumnya tanpa kehilangan penanda, riwayat yang memang dipertahankan, pengaturan, dan ekstensi yang kompatibel.
- Navigasi maju/mundur, muat ulang, hentikan muatan, bilah alamat, pencarian, saran, dan pintasan papan ketik/sentuh.
- Tab baru, tutup, pin, pindah, pulihkan tab tertutup, pulihkan sesi sesudah crash dan sesudah perangkat dimulai ulang.
- Penanda, riwayat, unduhan, cari di halaman, zoom, mode baca bila ditawarkan, cetak/PDF bila ditawarkan.
- Formulir, unggah berkas, unduh berkas besar, video, audio, WebGL/canvas, WebRTC bila diklaim, dan halaman dengan banyak skrip.
- Izin kamera, mikrofon, lokasi, notifikasi, clipboard, dan pop-up; tolak, izinkan, cabut, lalu uji lagi.
- Mode terang/gelap, skala tampilan, teks besar, pembaca layar, navigasi papan ketik, kontras tinggi, dan gerakan dikurangi.
- Bahasa Indonesia dan bahasa lain yang diklaim; teks RTL dan Unicode tidak merusak UI.
- Jaringan offline, lambat, putus di tengah, DNS gagal, sertifikat salah, dan server tidak menjawab.
- Satu tab crash, ekstensi crash, dan proses GPU/runtime bermasalah tidak menghilangkan seluruh sesi.
- Data profil terkunci/korup sebagian: aplikasi memberi pesan dan jalan pemulihan, bukan menghapus diam-diam.
- Tidak ada proses tertinggal sesudah tutup; tidak ada permintaan jaringan tak dinyatakan saat diam.

### 6.2 Windows

- Windows 10 dan 11 yang masih didukung, 64-bit; ARM64 hanya bila diklaim.
- Penginstal, pemasangan per pengguna/per mesin, hak administrator, dan copot pasang bersih.
- Keadaan runtime WebView2: sudah ada, belum ada, versi lama, dan pemasangan runtime gagal. Ukuran total dilaporkan.
- Jadikan browser bawaan melalui pengaturan Windows yang sah; tautan `http`, `https`, berkas HTML lokal, dan tautan dari aplikasi lain.
- Penskalaan 100%, 125%, 150%, 200%; banyak monitor dengan skala berbeda; jendela dipindah antar-monitor.
- Windows Defender/SmartScreen tidak dilawan dengan instruksi berbahaya; paket ditandatangani untuk rilis publik.
- Pintasan, menu konteks, seret berkas, clipboard, IME bahasa, dan aksesibilitas Narrator.
- Pembaruan saat aplikasi terbuka dan pemulihan bila pembaruan gagal.

### 6.3 Linux

- Minimal dua keluarga distro yang dinyatakan, misalnya Debian/Ubuntu dan Fedora, pada versi yang masih didukung. Distro lain tidak diklaim sebelum diuji.
- Paket yang dijanjikan benar-benar ada: misalnya `.deb`, `.rpm`, AppImage, Flatpak, atau Snap. Jangan menulis semua format bila hanya satu yang dibuat.
- Wayland dan X11 bila keduanya diklaim; penskalaan fraksional, banyak monitor, dan tema gelap.
- Ketergantungan sistem, sandbox, akselerasi GPU, codec media, dan perilaku bila pustaka tidak tersedia.
- Browser bawaan melalui `xdg-settings`/desktop environment yang diuji; tautan dari aplikasi lain.
- Izin berkas, portal berkas pada Flatpak/Snap, unduhan ke folder pengguna, dan akses kamera/mikrofon melalui mekanisme distro.
- Copot pasang tidak meninggalkan layanan atau berkas besar; data pengguna ditangani sesuai pernyataan.

### 6.4 macOS

- Versi macOS minimum dinyatakan; Apple silicon diuji pada perangkat nyata. Intel hanya bila biner dan pengujian Intel benar-benar ada.
- Paket `.dmg`/`.pkg`, penandatanganan, notarisasi, Gatekeeper, dan pembaruan.
- Jadikan browser bawaan, tautan dari aplikasi lain, berkas HTML lokal, dan skema URL.
- Retina, monitor eksternal, penskalaan, layar penuh, Spaces, dan banyak jendela.
- Izin kamera, mikrofon, lokasi, notifikasi, akses berkas, dan pencabutannya di Pengaturan Sistem.
- VoiceOver, navigasi papan ketik, teks besar, kontras, dan gerakan dikurangi.
- Perbedaan WKWebView dari Chromium dicatat dalam matriks fitur dan ekstensi.

### 6.5 Android

- Rentang versi Android minimum dan maksimum yang didukung dinyatakan. Uji perangkat nyata kelas rendah/menengah dan satu perangkat lebih baru; emulator hanya pelengkap.
- APK/AAB per ABI, ukuran unduhan, ukuran terpasang, dan perilaku penyimpanan hampir penuh.
- WebView sistem: versi, pembaruan melalui Play Store/sistem, dan perilaku WebView lama atau dinonaktifkan.
- Jadikan browser bawaan, intent `VIEW`, tautan aplikasi, unduhan, unggahan, dan pilihan berkas.
- Rotasi, layar terbelah, mode gelap, teks besar, TalkBack, papan ketik layar, dan gestur navigasi.
- Izin kamera, mikrofon, lokasi, notifikasi, dan berkas; cabut izin dari pengaturan Android lalu uji lagi.
- Aplikasi dibunuh sistem saat di latar, tekanan memori, baterai rendah, dan pemulihan tab/formulir.
- Jaringan seluler, Wi-Fi, mode pesawat, pergantian jaringan, dan penghemat data.
- **Batas ekstensi:** bila memakai WebView, UI dan README menyatakan ekstensi Chrome tidak didukung. Fitur pemblokir atau userscript pengganti tidak boleh dinamai ekstensi Chrome.

### 6.6 iOS/iPadOS

- Versi minimum dinyatakan; uji iPhone nyata dan iPad hanya bila iPad diklaim.
- TestFlight/App Store, penandatanganan, privasi App Store, dan pembaruan.
- Jadikan browser bawaan melalui mekanisme iOS; tautan dari aplikasi lain dan berkas lokal.
- WKWebView: batas API web, unduhan, unggahan, video layar penuh, WebRTC, dan penyimpanan situs diuji apa adanya.
- Izin kamera, mikrofon, lokasi, foto, notifikasi; cabut dari Pengaturan lalu uji lagi.
- VoiceOver, Dynamic Type, kontras, gerakan dikurangi, rotasi, dan Split View iPad bila diklaim.
- Tekanan memori, aplikasi dihentikan sistem, pemulihan sesi, dan tab banyak.
- **Batas ekstensi:** ekstensi Chrome/Chrome Web Store tidak dijanjikan. Bila kelak ada dukungan ekstensi Safari atau fitur konten lain, itu proyek dan matriks terpisah dengan nama yang tepat.

## 7. Tes ekstensi nyata

### 7.1 Prinsip matriks

“Ekstensi apa pun” diterjemahkan menjadi matriks yang dapat dibuktikan, bukan janji mutlak. Matriks fondasi minimal **24 ekstensi nyata** dari kategori berbeda, dipilih dari sumber resmi dan dicatat nama, versi, ID, sumber, tanggal uji, manifest version, izin, dan hasil. Ekstensi berbayar/berakun diuji sampai batas yang dapat dibuktikan tanpa memalsukan akun.

Kategori wajib:

| Kategori | Yang harus terbukti | Contoh jenis uji |
|---|---|---|
| Pemblokir iklan/pelacak | Aturan jaringan, pengecualian situs, statistik, pembaruan daftar | uBlock Origin Lite atau pemblokir MV3 nyata lain |
| Pengelola kata sandi | Popup, isian formulir, kunci otomatis, izin host | Ekstensi pengelola kata sandi nyata; akun uji khusus |
| Mode gelap/tampilan | Content script, perubahan CSS, situs pengecualian | Dark Reader atau sejenis |
| Penerjemah | Popup, seleksi teks, menu konteks, permintaan jaringan | Ekstensi penerjemah nyata |
| Userscript | Injeksi skrip, penyimpanan, pembaruan skrip | Tampermonkey atau sejenis |
| Alat pengembang | Panel DevTools, inspeksi halaman | React/Vue DevTools atau sejenis |
| Produktivitas | Side panel, tab, penanda, tangkapan layar | Ekstensi catatan/tangkapan layar nyata |
| Unduhan/media | Izin unduhan, nama berkas, progres | Ekstensi pengelola unduhan nyata |
| Privasi/cookie | Izin cookie, penghapusan data, host permission | Ekstensi pengelola cookie nyata |
| Aksesibilitas | Perubahan DOM, pintasan, pembacaan halaman | Ekstensi aksesibilitas nyata |
| Ekstensi MV2 lama | Dinyatakan didukung, terbatas, atau ditolak dengan pesan jelas | Ekstensi MV2 nyata yang masih sah diperoleh |
| Ekstensi besar/berat | RAM, startup, service worker, banyak aturan | Ekstensi dengan basis data/aturan besar |

Nama contoh di atas adalah calon uji, bukan klaim kompatibilitas dan bukan afiliasi.

### 7.2 Alur wajib untuk setiap ekstensi

1. Temukan dari katalog/sumber yang dinyatakan; halaman detail menampilkan pengembang, versi, ukuran, izin, dan sumber.
2. Pasang langsung dari UI Ompong tanpa menyuruh pengguna mengunduh dan menyeret berkas secara manual, bila itu janji produknya.
3. Sebelum pasang, izin ditampilkan dalam Bahasa Indonesia yang dapat dipahami. Izin berbahaya tidak disembunyikan di teks kecil.
4. Sesudah pasang: ikon, popup, halaman opsi, menu konteks, pintasan, content script, dan fungsi utama bekerja.
5. Matikan, hidupkan, pin/unpin, atur izin per situs, izinkan/larang mode privat, lalu copot pasang.
6. Mulai ulang browser; ekstensi, data, dan pengaturannya tetap benar.
7. Perbarui ke versi lebih baru; perubahan izin meminta persetujuan ulang.
8. Ekstensi rusak/crash tidak menjatuhkan browser dan dapat dinonaktifkan dari UI pemulihan.
9. Copot pasang menghapus kode dan menyatakan data apa yang ikut dihapus atau dipertahankan.
10. RAM, startup, dan permintaan jaringan ekstensi dicatat terpisah dari browser kosong.

### 7.3 API yang harus dipetakan satu per satu

Untuk setiap API, statusnya hanya boleh **didukung**, **sebagian**, **tidak didukung**, atau **belum diuji**:

- Manifest V3 dan Manifest V2.
- `action`/popup, badge, halaman opsi, side panel, DevTools panel.
- Content script, `scripting`, isolated world, dan injeksi CSS.
- Service worker/background, alarm, storage lokal/sinkron/sesi.
- `tabs`, `windows`, `history`, `bookmarks`, `sessions`.
- `cookies`, `downloads`, `clipboardRead/Write`, `notifications`.
- `declarativeNetRequest`, `webRequest`, `webNavigation`, `proxy`.
- Host permission, izin opsional, `activeTab`, dan izin per situs.
- Menu konteks, perintah papan ketik, omnibox, pencarian.
- Native messaging, bila diklaim; ini permukaan keamanan tinggi dan tidak boleh hidup diam-diam.
- Pembaruan ekstensi, kebijakan perusahaan, dan pemasangan dari luar katalog.

Satu ekstensi yang kebetulan berjalan tidak membuktikan seluruh API yang tercantum di manifestnya benar-benar bekerja.

### 7.4 Keamanan CRX dan izin

| Pemeriksaan | Gerbang |
|---|---|
| Sumber | Hanya katalog/sumber yang dinyatakan; URL unduhan, pengembang, ID, versi, dan hash dicatat. |
| Integritas | Tanda tangan CRX dan hash diverifikasi. Paket yang diubah satu byte harus ditolak. |
| Identitas | ID ekstensi cocok dengan kunci publik/paket; ekstensi lain tidak dapat menimpa ID yang sama. |
| Manifest | Manifest tidak valid, kunci duplikat, versi aneh, dan berkas hilang ditolak dengan pesan aman. |
| Path traversal/zip slip | Entri `../`, jalur absolut, symlink berbahaya, dan nama berkas Windows terlarang tidak menulis keluar folder ekstensi. |
| Bom arsip | Batas ukuran unduhan, ukuran sesudah dibuka, jumlah berkas, dan rasio kompresi; kegagalan tidak memenuhi disk. |
| Izin awal | Semua izin dan host permission ditampilkan sebelum pasang; `<all_urls>` dan izin cookie/history/downloads/clipboard diberi penjelasan khusus. |
| Eskalasi izin | Pembaruan yang menambah izin/host tidak aktif sebelum pengguna menyetujui. Menolak tidak merusak versi lama tanpa jalan kembali. |
| Izin opsional | Diminta saat fungsi dipakai, dapat ditolak, dan penolakan tidak membuat ekstensi berputar meminta terus. |
| Remote code | Kode jarak jauh yang melanggar kebijakan MV3 ditolak/dibatasi sesuai aturan yang dinyatakan; halaman ekstensi tidak menjadi jalan menjalankan kode sembarang. |
| CSP dan halaman ekstensi | Halaman ekstensi tidak dapat mengakses berkas lokal, halaman internal, atau data ekstensi lain. |
| Isolasi | Ekstensi tidak membaca kata sandi, cookie, riwayat, atau tab di luar izinnya. Uji negatif wajib, bukan hanya fungsi positif. |
| Mode privat | Ekstensi mati secara bawaan; menghidupkan satu ekstensi tidak menghidupkan semuanya. |
| Native messaging | Host asli harus terdaftar, identitasnya diverifikasi, pengguna tahu aplikasi lokal apa yang dihubungkan, dan pencabutan bekerja. |
| Pembaruan | URL pembaruan memakai HTTPS, tanda tangan/hash diverifikasi, penurunan versi berbahaya dicegah, dan pembaruan gagal tidak meninggalkan ekstensi setengah terpasang. |
| Blokir/revokasi | Ekstensi berbahaya yang diketahui dapat dinonaktifkan/diblokir dengan penjelasan dan jalan banding/pemulihan data. |
| Sideload/pengembang | Mode pengembang diberi peringatan jelas, tidak aktif diam-diam, dan ekstensi tak bertanda tangan ditandai terus-menerus. |
| Data ekstensi | Penyimpanan per ekstensi terpisah, kuota jelas, hapus data bekerja, dan ekstensi lain tidak dapat membacanya. |
| Jaringan ekstensi | Host tujuan ekstensi dapat diaudit; ekstensi tidak memakai nama/proses browser untuk menyembunyikan telemetrinya. |
| Rantai pasok katalog | Bila Ompong membuat katalog sendiri: peninjauan, pemindaian malware, penandatanganan, pencabutan, dan tanggung jawab hukum/operasional harus dirancang sebelum katalog dibuka. Mengambil katalog pihak ketiga harus sesuai izin dan syarat layanannya. |

Uji keamanan memakai paket uji yang dibuat sendiri untuk kasus rusak/berbahaya. Auditor tidak menjalankan CRX tak dikenal dari sumber acak pada mesin utama.

### 7.5 Gerbang kelulusan ekstensi

- Minimal 24 ekstensi matriks dicoba; minimal **90% fungsi utama** yang dijanjikan lulus pada OS desktop yang diklaim.
- Tidak ada kegagalan P0 keamanan/izin, walaupun persentase fungsi tinggi.
- Setiap kegagalan dicatat per ekstensi dan API penyebabnya; README menampilkan batas yang diketahui.
- Pemasangan langsung dari UI berhasil tanpa langkah manual tersembunyi.
- Ekstensi yang tidak kompatibel ditolak sebelum pasang atau diberi peringatan spesifik, bukan terpasang lalu diam-diam tidak bekerja.
- Klaim publik menyebut jumlah dan kategori yang teruji, bukan “apa pun”.

## 8. Benchmark adil melawan Madify

### 8.1 Syarat sebelum angka boleh dibandingkan

- Versi Madify dan Ompong dicatat; keduanya versi rilis yang dapat diperoleh pengguna, bukan build khusus benchmark.
- Perangkat, OS, jaringan, DNS, lokasi, akun, profil, ekstensi, pemblokir, dan halaman sama.
- Keadaan cache dipisah: kosong melawan kosong, hangat melawan hangat.
- Pengaturan bawaan dibandingkan dengan pengaturan bawaan. Pengaturan khusus boleh diuji sebagai skenario kedua, diberi label jelas.
- Jumlah tab, isi tab, urutan buka, waktu tunggu, dan tindakan pengguna sama.
- Layar, skala, mode daya, suhu awal, aplikasi latar, dan pembaruan OS dicatat.
- Bila Madify tidak tersedia untuk OS/perangkat yang sama, tidak ada klaim perbandingan untuk OS itu.
- Tidak memasang ekstensi berat hanya di Madify, tidak membersihkan cache hanya di Ompong, dan tidak memilih halaman yang diketahui menguntungkan satu pihak.
- Korpus halaman mencakup halaman lokal tetap, artikel, halaman berat skrip, video, aplikasi web, dan halaman yang pernah dikeluhkan lag. Halaman yang berubah cepat diberi cap waktu dan salinan pengukuran.

### 8.2 Skenario wajib

1. Start dingin dan hangat ke interaktif.
2. Buka pertama profil bersih dan permintaan jaringan diam.
3. Satu halaman lokal dan satu halaman web nyata, cache kosong dan hangat.
4. 10 tab campuran, pindah tab, gulir, dan ketik saat tab lain memuat.
5. 50 tab dengan kebijakan tidur masing-masing browser; nyatakan perbedaan kebijakan agar perbandingan tidak menipu.
6. Pasang, hidupkan, dan pakai ekstensi matriks yang sama bila kedua browser mendukungnya.
7. Unduhan besar sambil navigasi.
8. Jaringan dibatasi latensi/kehilangan paket yang sama.
9. Pemakaian 30 menit untuk kebocoran RAM, panas, dan baterai pada laptop/perangkat seluler.
10. Pemulihan sesi dan tab crash.

### 8.3 Cara membaca hasil

- Laporkan median, p95, rentang, dan jumlah pengulangan untuk kedua browser.
- Selisih kecil di dalam varians disebut **setara/belum terbukti unggul**, bukan menang.
- Klaim “lebih cepat” hanya untuk metrik dan skenario yang benar-benar unggul. Menang startup tidak berarti menang jaringan.
- Klaim “lebih ringan” harus menyebut RAM, disk, atau baterai yang diukur. Menang disk tidak berarti menang RAM.
- Kekalahan pada skenario penting tetap diterbitkan dalam laporan internal dan ringkasan publik yang jujur.
- Data mentah, skrip, versi, dan konfigurasi disimpan agar pihak lain dapat mengulang.
- Tangkapan layar Task Manager/Activity Monitor pada satu detik bukan benchmark.

### 8.4 Mengurai keluhan lag jaringan Madify

Untuk setiap halaman yang terasa lag, catat garis waktu: ketuk/Enter, DNS, koneksi, TLS, permintaan, byte pertama, byte terakhir, render pertama, muat utama, dan interaktif. Pisahkan:

- antrean di browser;
- DNS lambat;
- TLS/sertifikat;
- server lambat;
- banyak permintaan pihak ketiga;
- skrip halaman menahan render;
- cache tidak bekerja;
- ekstensi/pemblokir memperlambat;
- UI browser membeku walaupun jaringan sudah selesai.

Ompong hanya boleh mengklaim memperbaiki bagian yang terbukti berasal dari browser. Bila server atau jaringan pengguna penyebabnya, laporan harus mengatakannya.

## 9. Cek repo GitHub profesional

Repo publik Bos yang sudah ada disebut dalam konteks sebagai `dembinsky28/Ompong` dan baru berisi README. Audit repo tidak menganggap repo profesional hanya karena publik.

### 9.1 README

- Nama produk, logo final, satu kalimat fungsi, dan status tahap yang jujur di bagian atas.
- Tangkapan layar asli dari build yang disebut versinya; mockup konsep diberi label konsep.
- Platform yang didukung dan perbedaan fitur per platform dalam tabel, termasuk batas ekstensi iOS/Android.
- Cara pasang untuk pengguna, cara bangun untuk pengembang, dan syarat perangkat lunak yang persis.
- Fitur yang sudah ada dipisah dari rencana. Rencana tidak ditulis dengan kata kerja selesai.
- Angka performa hanya dengan tautan metode dan data benchmark.
- Privasi, telemetri, sinkronisasi, dan pembaruan dijelaskan singkat dengan tautan dokumen lengkap.
- Lisensi, kontribusi, keamanan, dukungan, dan peta jalan ditautkan.
- Bahasa utama konsisten; bila dwibahasa, kedua versi tidak saling bertentangan.
- Tidak ada lencana palsu: CI, unduhan, cakupan tes, rilis, dan lisensi harus menunjuk keadaan nyata.
- Tidak ada teks contoh templat, `TODO` yang menjanjikan fitur, tautan mati, atau nama produk lain yang tertinggal.

### 9.2 Struktur dan dokumen

- `LICENSE` dipilih Bos dan sesuai dependensi; pemberitahuan pihak ketiga disertakan.
- `SECURITY.md`: versi didukung, cara lapor kerentanan secara privat, target tanggapan, dan kebijakan pengungkapan.
- `CONTRIBUTING.md`: cara menyiapkan lingkungan, gaya kode, tes wajib, dan cara mengirim perubahan.
- `CODE_OF_CONDUCT.md` bila menerima kontribusi publik.
- `CHANGELOG.md` atau catatan rilis yang membedakan fitur, perbaikan, keamanan, dan perubahan yang mematahkan.
- Dokumen arsitektur, keputusan arsitektur (ADR), model ancaman, kebijakan privasi, dan matriks kompatibilitas ekstensi.
- `.gitignore` benar; tidak ada rahasia, profil browser, cache, kunci penandatanganan, atau berkas build besar di riwayat Git.
- Struktur folder dapat dipahami orang baru; berkas hasil generate ditandai dan tidak dicampur dengan sumber.

### 9.3 CI dan kualitas

- CI berjalan pada setiap pull request untuk OS yang diklaim, bukan hanya Linux bila produk mengklaim Windows/macOS.
- CI mencakup build bersih, tes unit, tes integrasi, lint/format, pemindaian rahasia, pemindaian dependensi/CVE, dan pemeriksaan lisensi.
- Tes UI/ekstensi penting berjalan otomatis atau mempunyai daftar manual bertanggal yang ditautkan dari CI/rilis.
- Artefak CI diberi nama versi/commit; rilis publik mempunyai checksum dan tanda tangan platform.
- Kegagalan CI tidak dilewati dengan mematikan tes tanpa catatan alasan dan tanggal peninjauan.
- Dependensi diperbarui terjadwal; pembaruan mesin render mempunyai pemilik dan tenggat keamanan.
- Branch utama terlindungi, perubahan besar melalui pull request, dan riwayat commit dapat dibaca manusia.
- SBOM atau inventaris dependensi tersedia untuk rilis publik.

### 9.4 Templat dan pengelolaan proyek

- Templat issue bug meminta OS, versi Ompong, versi mesin, langkah reproduksi, hasil diharapkan, hasil nyata, dan log yang sudah dibersihkan.
- Templat fitur meminta masalah pengguna dan platform, bukan hanya nama fitur.
- Templat laporan keamanan mengarahkan ke jalur privat, bukan issue publik.
- Templat pull request meminta cakupan, tes yang dijalankan, tangkapan layar untuk UI, risiko privasi/keamanan, dan perubahan izin ekstensi.
- Label, milestone, dan papan proyek mencerminkan pekerjaan nyata; tidak ada label “selesai” untuk mockup.
- Rilis mempunyai nomor versi konsisten di aplikasi, repo, penginstal, dan catatan rilis.
- Dukungan pengguna mempunyai saluran dan batas waktu tanggapan yang realistis.

### 9.5 Tahan otomatis repo

Rahasia tercommit, lisensi bertentangan, CI hijau palsu, README mengklaim fitur belum ada, tangkapan layar mockup disajikan sebagai aplikasi nyata, atau tidak ada jalur laporan keamanan.

## 10. Cek logo dan mockup detail kecil

### 10.1 Logo Celah Perisai

- Konsep terbaca sebagai perisai dengan celah yang disengaja, bukan retak acak, daun, tetes air, atau huruf yang tidak direncanakan.
- Palet petrol/teal/tulang dipakai konsisten; kode warna final dicatat dan tidak berubah antar-berkas.
- Uji ukuran **16, 24, 32, 48, 64, 128, dan 512 px**. Pada 16 px bentuk utama dan celah tetap dapat dibedakan; detail yang hilang harus disederhanakan dalam varian kecil, bukan dibiarkan menjadi noda.
- Uji di latar terang, gelap, petrol, teal, dan tulang; di bilah tugas/dock, tab browser, favicon, ikon aplikasi Android/iOS, dan README.
- Versi satu warna, versi garis, dan versi tanpa teks tersedia bila dibutuhkan. Logo tidak bergantung pada gradasi tipis untuk terbaca.
- Ruang aman, ukuran minimum, ketebalan garis, radius sudut, dan larangan distorsi dicatat.
- Tidak ada bayangan, kilau, bevel, atau tekstur AI yang membuat ikon kotor pada ukuran kecil.
- Berkas sumber vektor rapi: titik jangkar wajar, bentuk tertutup, tidak ada serpihan, dan ekspor PNG/ICO/ICNS tajam.
- Logo tidak menyerupai logo browser/ekstensi lain sampai menimbulkan kebingungan merek.
- Nama “Ompong” pada lockup terbaca; huruf tidak tertukar, jarak antarhuruf wajar, dan teks tidak menjadi bagian yang hilang pada ikon kecil.

### 10.2 Kontras dan keterbacaan

- Teks normal memenuhi kontras minimal **4,5:1**; teks besar dan ikon penting minimal **3:1** terhadap latarnya.
- Keadaan fokus papan ketik terlihat jelas dan tidak hanya dibedakan oleh warna.
- Tab aktif, tab tidur, tab bunyi, dan tab crash dapat dibedakan tanpa menebak.
- Izin berbahaya, peringatan sertifikat, dan unduhan berbahaya tidak memakai warna/teks yang menenangkan secara menyesatkan.
- Ukuran teks UI minimum dapat dibaca pada skala 100%; teks penting tidak dipotong pada jendela sempit atau bahasa yang lebih panjang.
- Semua teks mockup adalah teks nyata yang benar ejaannya. Teks acak, huruf meleleh, ikon tanpa makna, dan angka palsu adalah AI Slop dan alasan tahan.

### 10.3 Mockup

Mockup fondasi minimal menampilkan keadaan nyata berikut, bukan hanya halaman awal yang indah:

1. Jendela desktop dengan 1 tab, 10 tab, dan tab meluap.
2. Halaman tab baru, bilah alamat fokus, saran pencarian, dan riwayat.
3. Panel ekstensi: katalog, detail, izin sebelum pasang, ekstensi terpasang, nonaktif, dan tidak kompatibel.
4. Pengaturan privasi, izin situs, hapus data, dan mode privat.
5. Unduhan berjalan, gagal, dan berkas berbahaya.
6. Kesalahan offline, DNS, sertifikat, tab crash, dan pembaruan gagal.
7. Android dan iOS dengan perbedaan fitur yang jujur, terutama ekstensi.
8. Mode gelap, teks besar, jendela sempit, dan skala tampilan tinggi.

Setiap mockup diperiksa pada 100% dan diperkecil: perataan, jarak, ikon sejajar, sudut, bayangan, ketebalan garis, judul tab, favicon, tombol tutup, dan teks kecil. Mockup yang belum menjadi fungsi diberi label **KONSEP** di laporan penyerahan.

### 10.4 Anti AI Slop visual

Tahan bila ditemukan: gradasi generik tanpa alasan, kaca buram berlebihan, kartu melayang di semua tempat, ikon tidak satu keluarga, bayangan tidak konsisten, ruang kosong besar menutupi fungsi belum ada, teks pemasaran menggantikan UI, atau tampilan meniru Madify/Chrome sampai identitas Celah Perisai hilang.

## 11. Keparahan temuan

| Tingkat | Arti | Contoh |
|---|---|---|
| P0 — Penghalang | Bahaya keamanan/privasi, klaim menyesatkan, data hilang, atau fungsi inti tidak dapat dipakai | Ekstensi membaca cookie tanpa izin; sandbox mati; klaim ekstensi iOS palsu; pembaruan tak bertanda tangan |
| P1 — Berat | Fungsi penting gagal pada platform/ekstensi yang diklaim atau gerbang utama terlewat | 10 tab melewati RAM; ekstensi utama gagal; start dingin jauh di atas gerbang; repo tanpa jalur keamanan |
| P2 — Sedang | Cacat nyata dengan jalan memutar | Ikon 16 px kurang jelas; pesan kesalahan membingungkan; satu distro belum rapi |
| P3 — Kecil | Poles dan konsistensi | Jarak ikon tidak rata; teks bantuan kurang tepat; label repo belum lengkap |

Skor angka boleh dipakai untuk melihat kemajuan, tetapi **P0 selalu TAHAN** dan P1 pada cakupan yang diklaim juga **TAHAN**. Skor 95 tidak menutupi satu P0.

## 12. Format vonis

Setiap audit memakai format berikut. Tidak ada vonis lisan tanpa tabel ini.

```markdown
# Vonis Audit Ompong Browser

- Build/commit:
- Versi aplikasi:
- Versi mesin render/runtime:
- Platform dan perangkat:
- Cakupan yang diaudit:
- Cakupan yang TIDAK diaudit:
- Tanggal dan auditor:
- Bukti: tautan/path data mentah, rekaman, tangkapan layar, log bersih

## Hasil gerbang
| Gerbang | Target | Hasil terukur | Metode | Status |
|---|---:|---:|---|---|
| RAM 1 tab kosong |  |  |  | LULUS/TAHAN/TIDAK TERUJI |
| RAM 10 tab |  |  |  |  |
| Disk total |  |  |  |  |
| Startup dingin |  |  |  |  |
| Jaringan vs Madify |  |  |  |  |
| Ekstensi matriks |  |  |  |  |
| Privasi |  |  |  |  |
| Keamanan |  |  |  |  |
| Repo GitHub |  |  |  |  |
| Logo/mockup |  |  |  |  |

## Temuan
| ID | Tingkat | Temuan | Bukti | Dampak | Perbaikan yang diminta | Uji ulang |
|---|---|---|---|---|---|---|

## Klaim yang diizinkan
- 

## Klaim yang tetap dilarang
- 

## Vonis akhir
LULUS / TAHAN

Alasan vonis dalam satu paragraf, menyebut penghalang terbesar dan batas cakupan.
```

### 12.1 Aturan vonis akhir

- **LULUS** hanya untuk build, platform, dan cakupan yang tertulis. Lulus fondasi bukan lulus rilis.
- **TAHAN** bila ada P0, P1 pada cakupan klaim, gerbang utama tidak teruji, data mentah tidak ada, atau klaim publik melebihi bukti.
- Tidak ada “lulus bersyarat” untuk diserahkan sebagai selesai. Syarat yang belum dipenuhi berarti **TAHAN** dengan daftar perbaikan.
- Perbaikan diuji ulang pada build baru. Temuan ditutup dengan bukti baru, bukan dengan mengubah kata-kata laporan.
- Bila Bos mengubah target atau menerima batas tertentu, keputusan itu dicatat tanggal dan bunyinya; auditor kemudian menilai terhadap target baru, bukan menghapus temuan lama.

## 13. Urutan audit fondasi yang disarankan

1. Kunci keputusan arsitektur per platform dan batas ekstensi sebelum menulis kode besar.
2. Buat prototipe satu desktop, ukur RAM/disk/startup/jaringan terhadap gerbang.
3. Buktikan pemasangan dan pengelolaan ekstensi dengan matriks kecil, lalu perluas ke 24 ekstensi.
4. Uji keamanan CRX/izin dan privasi sebelum katalog dibuka ke pengguna.
5. Benchmark melawan Madify dengan protokol adil; terbitkan kekalahan juga.
6. Perluas ke OS lain satu per satu; jangan mengklaim multi-OS dari kode bersama.
7. Rapikan repo, CI, lisensi, keamanan, dan rilis sebelum undangan publik.
8. Kunci logo 16 px dan mockup keadaan nyata sebelum materi pemasaran dibuat.

Fondasi yang baik bukan yang paling berani mengklaim. Fondasi yang baik adalah yang batasnya jelas, ukurannya dapat diulang, ekstensinya terbukti satu per satu, dan kegagalannya terlihat sebelum sampai ke Bos.
