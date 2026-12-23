OMPONG BROWSER 0.1.0 — ANDROID (BUILD UJI DEBUG)
================================================

Berkas : Ompong-0.1.0-android.apk
Ukuran : 82.941 byte (sekitar 81 KB)
SHA-256: f9e3c4af9fcf4696c786c9282cd2cfc72c79e29eb2d7de30395bac36c03c9524
Paket  : id.sangdapa.ompong, versionCode 1, versionName 0.1.0
Syarat : Android 8.0 (API 26) ke atas; target Android 15 (API 35).
         HP uji Bos (Tecno Spark 10 Pro, Android 13, arm64) memenuhi syarat.
         APK tidak memuat kode native, jadi jalan di arm64 maupun x86_64.
Tanda tangan: kunci debug lokal "CN=Ompong Debug" (skema v2+v3 terverifikasi).
         Ini BUKAN rilis Play Store. Bila nanti ada build dengan kunci lain,
         aplikasi lama harus dihapus dulu sebelum memasang yang baru.

CARA PASANG DI HP
-----------------
1. Salin APK ke HP, ketuk berkasnya, izinkan "pasang aplikasi tidak dikenal"
   untuk aplikasi File/browser yang dipakai membuka APK bila diminta.
2. Buka "Ompong" dari laci aplikasi.
3. Uji berurutan daftar di bawah; catat yang gagal beserta langkahnya
   dan tangkapan layar bila bisa.

YANG SUDAH TERBUKTI DI VM (BUKAN DI HP)
---------------------------------------
- Unit test logika Shield + normalisasi alamat: 44/44 lulus
  (termasuk naik HTTP->HTTPS non-lokal dan pengecualian localhost)
  (platform/android/app/run-tests.sh; keluaran di bukti/unit-test.txt).
  Daftar filter asli terbaca: 236 aturan jaringan, 28 kosmetik, 2 diabaikan
  (scriptlet +js YouTube/Spotify yang belum diimplementasikan).
- aapt2 dump badging/permissions: paket, versi, min/target SDK, izin
  (INTERNET, ACCESS_NETWORK_STATE, POST_NOTIFICATIONS), activity launcher,
  dan intent VIEW http/https + SEND text/plain terkonfirmasi di APK final
  (bukti/aapt2.txt).
- apksigner verify: lulus skema v2 dan v3, 1 penanda tangan;
  zipalign -c: OK (bukti/apksigner-zipalign.txt).
- Isi APK: classes.dex, adaptive icon (mipmap-anydpi-v26 + foreground
  cincin Ompong; fallback PNG 192), network_security_config, dan
  assets/filters/ompong-default.txt yang hash-nya sama persis sumber repo.
- Keamanan (perbaikan audit A-1, terverifikasi di APK terkompilasi):
  usesCleartextTraffic=false; network security config hanya mengizinkan
  cleartext ke localhost/*.localhost dan 127.0.0.1, trust anchor CA sistem
  saja; HTTP non-lokal dinaikkan ke HTTPS; mixed content
  MIXED_CONTENT_NEVER_ALLOW (halaman HTTPS tidak memuat subresource HTTP);
  galat sertifikat SSL ditolak bawaan tanpa tombol "Tetap lanjut" (dialog
  hanya memberi tahu alasan). Perilaku runtime-nya tetap belum terbukti
  sampai diuji di HP.
- Emulator TIDAK bisa jalan di VM ini, sudah dicoba dan gagal persis:
  "ERROR | x86_64 emulation currently requires hardware acceleration!
   CPU acceleration status: KVM requires a CPU that supports vmx or svm"
  (bukti/emulator.log; AVD ompong33 Android 13 x86_64). Jadi belum ada
  bukti screenshot/runtime dari emulator maupun HP. HP Bos adalah
  pembuktian runtime pertama.

DAFTAR UJI DI HP (per fungsi)
-----------------------------
[ ] Beranda: jam + sapaan + tanggal Indonesia benar; gradasi gelap,
    shortcut YouTube/Google/Wikipedia tampil; RAM pill menunjukkan angka MB.
[ ] Address pill: ketik "detik.com" -> terbuka; ketik kata pencarian ->
    hasil DuckDuckGo; tombol kembali/maju bekerja.
[ ] Shield: buka situs berita beriklan, ketuk "Shield" di bar bawah ->
    penghitung naik, domain yang diblokir tercantum. Matikan Shield untuk
    situs itu dari panel -> halaman muat ulang. Catatan jujur: daftar awal
    236 aturan, bukan EasyList; iklan YouTube/Spotify first-party yang
    menyatu dengan stream TIDAK dijanjikan hilang — laporkan hasil nyatanya.
[ ] Tab: menu > Tab baru / Tab privat baru; tombol [n] pindah tab;
    tutup tab aktif dari daftar tab. Tab privat tidak masuk Riwayat.
[ ] Keamanan: ketik alamat http:// situs biasa -> terbuka sebagai https://;
    situs sertifikat rusak (mis. expired.badssl.com) -> koneksi diblokir,
    TIDAK ada tombol lanjut; ikon launcher tampil utuh (adaptive icon).
[ ] Cookie privat: login situs di tab privat, tutup tab privat TERAKHIR,
    buka situs itu di tab biasa -> cookie sesi privat seharusnya bersih
    (catatan: akun situs sama di tab biasa bisa ikut keluar, dan DOM
    storage/localStorage TIDAK ikut bersih — lihat batas).
[ ] Bookmark: bintang ★ menambah/menghapus; menu > Bookmark membuka lagi.
[ ] Riwayat: menu > Riwayat; "Hapus semua" membersihkan.
[ ] Unduhan: unduh berkas dari web -> notifikasi unduhan, berkas ada di
    Download/Ompong; menu > Unduhan mencantumkannya.
    (Unduhan blob: belum didukung.)
[ ] Ekstensi & userscript: menu > Ekstensi & userscript. Jujur: ekstensi
    Chrome/Chrome Web Store TIDAK bisa dipasang (WebView tidak mendukung).
    Yang diuji: aktifkan "Mode gelap paksa" / "Perbesar teks", muat ulang
    halaman, lihat efeknya; tambah userscript sendiri bila mau.
[ ] Pengaturan: matikan/nyalakan Shield, cookie pihak ketiga, JavaScript;
    ganti mesin pencari ke Google; bersihkan data.
[ ] Mode desktop dari menu; cari di halaman; bagikan; salin tautan.
[ ] Buka tautan http/https dari aplikasi lain -> pilihan Ompong muncul.
[ ] Putar layar, tombol Back Android, keluar-masuk aplikasi: tidak crash,
    tab tetap ada.
[ ] Video fullscreen (YouTube web) dan tombol Back keluar fullscreen.
[ ] Unggah berkas di situs yang meminta file (pemilih berkas muncul).

BATAS YANG DIKETAHUI (JANGAN DIANGGAP BUG BARU)
-----------------------------------------------
- Ekstensi Chrome belum didukung; jalur penuh butuh mesin GeckoView/
  Chromium (belum dibangun).
- Izin kamera/mikrofon dari web ditolak dengan pesan.
- Cookie tab privat: WebView hanya punya satu CookieManager global, jadi
  SELAMA tab privat terbuka cookie berbagi dengan tab biasa (bukan isolasi
  penuh). Mitigasi sekarang: cookie pihak ketiga selalu mati di privat;
  saat tab privat terakhir ditutup (atau aplikasi ditutup normal) cookie
  sesi dibersihkan dan cookie host yang disentuh privat dihapus. Batasnya:
  akun situs yang sama di tab biasa bisa ikut keluar; cookie persistent
  ber-path/domain yang tidak terbaca mungkin tersisa; force-stop/crash
  melewatkan pembersihan. Isolasi penuh butuh multi-profile AndroidX
  WebKit/GeckoView (belum ada). Privat juga = riwayat tidak dicatat +
  cache dibersihkan saat tab ditutup.
- DOM storage privat: localStorage/IndexedDB (WebStorage global WebView)
  berbagi antara tab privat dan tab biasa SELAMA privat terbuka; saat tab
  privat terakhir ditutup origin yang tercatat dihapus (deleteOrigin),
  dengan konsekuensi data origin sama milik tab biasa ikut terhapus.
  Origin tak tercatat/force-stop bisa tersisa.
- Situs yang hanya punya HTTP (tanpa HTTPS) tidak akan terbuka: cleartext
  dimatikan kecuali localhost/127.0.0.1. Itu disengaja (audit A-1).
- Daftar filter awal kecil; sebagian iklan/pelacak akan lolos.
- Belum ada sinkronisasi, pengelola kata sandi, atau update otomatis.

Sumber: platform/android/app/ (build.sh membangun ulang APK ini;
run-tests.sh menjalankan unit test). Tidak di-push ke GitHub.
