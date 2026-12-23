# Ompong Browser — Android (0.1.0)

Aplikasi Android nyata: Java + WebView sistem, tanpa Gradle/AndroidX,
dibangun manual dengan `aapt2` + `javac` + `d8` + `zipalign` + `apksigner`
(lihat `build.sh`). UI gelap mengikuti `design/mockups/v2-mobile.png`:
address pill + RAM pill (PSS proses asli), beranda jam/sapaan/pencarian/
shortcut, bottom bar (kembali, maju, Shield + penghitung, bookmark,
jumlah tab, menu).

## Fungsi

- Tab (baru, privat, tutup, pindah), navigasi, mode desktop, cari di halaman,
  bagikan, salin tautan, intent VIEW/SEND dari aplikasi lain.
- Bookmark, riwayat (tab privat tidak dicatat), unduhan via DownloadManager
  ke `Download/Ompong`, pengaturan (Shield, cookie pihak ketiga, JavaScript,
  mesin pencari, bersihkan data).
- **Ompong Shield**: `shouldInterceptRequest` memblokir domain/path dari
  `assets/filters/ompong-default.txt` (disalin dari sumber repo saat build),
  aturan kosmetik `##` diinjeksikan sebagai CSS, panel per situs dengan
  penghitung + domain terakhir diblokir + whitelist per situs.
- **Ekstensi — subset jujur**: WebView Android tidak mendukung ekstensi
  Chrome/Chrome Web Store, jadi uBlock Origin dsb. belum bisa dipasang.
  Yang bekerja: Shield bawaan + userscript (3 bawaan, bisa tambah sendiri).
  Jalur ekstensi penuh (GeckoView/Chromium) belum terbukti dan tidak
  diklaim di sini.

## Batas yang diketahui

- Izin kamera/mikrofon web ditolak; unduhan `blob:` tidak didukung;
  `target=_blank` membuka tab baru hanya bila WebView memicunya.
- Keamanan (audit A-1): `usesCleartextTraffic=false` + network security
  config sempit (cleartext hanya localhost/*.localhost dan 127.0.0.1, CA
  sistem saja), HTTP non-lokal dinaikkan ke HTTPS, mixed content
  `MIXED_CONTENT_NEVER_ALLOW`, galat SSL ditolak tanpa opsi lanjut.
  Situs HTTP-saja tidak terbuka — disengaja.
- Cookie privat: satu `CookieManager` global WebView, jadi selama privat
  terbuka cookie berbagi dengan tab biasa. Cookie pihak ketiga mati di
  privat; menutup tab privat terakhir membersihkan cookie sesi + cookie
  host yang disentuh privat (akun situs sama di tab biasa bisa ikut
  keluar; cookie ber-path tak terbaca bisa tersisa; force-stop melewatkan
  pembersihan). Isolasi penuh butuh multi-profile AndroidX WebKit/
  GeckoView.
- DOM storage privat: `WebStorage` juga global per aplikasi, jadi
  selama tab privat terbuka localStorage/IndexedDB berbagi dengan tab
  biasa (situs di tab biasa bisa membaca yang ditulis privat dan
  sebaliknya). Saat tab privat terakhir ditutup (atau `onDestroy`
  dengan privat masih terbuka), origin yang tercatat disentuh privat
  dihapus lewat `WebStorage.deleteOrigin` (dicocokkan juga terhadap
  kunci `getOrigins`). Konsekuensi: data origin yang sama milik tab
  biasa ikut terhapus, sama seperti cookie di atas. Batas: origin tak
  tercatat (mis. dari service worker tanpa permintaan terintersep,
  atau melebihi batas catat 500 origin) bisa tersisa, dan force-stop/
  crash melewatkan pembersihan. Isolasi penuh tetap butuh
  multi-profile AndroidX WebKit/GeckoView.
- Adaptive icon `mipmap-anydpi-v26` (foreground cincin merek di safe zone,
  latar krem) + fallback PNG 192.
- Daftar filter bawaan masih awal, bukan EasyList lengkap; iklan
  first-party yang menyatu dengan stream tidak dijanjikan hilang.
- APK debug bertanda tangan kunci debug lokal, bukan rilis Play Store.

## Build & uji

```sh
# butuh JDK 17 + Android SDK (build-tools 35, platform 35)
./run-tests.sh   # unit test JVM logika Shield + Urls
./build.sh       # menghasilkan ../../../dist/Ompong-0.1.0-android.apk
```
