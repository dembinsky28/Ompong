# Ompong — Android

Status 0.1.0: aplikasi nyata di `app/` (Java + WebView sistem, tanpa
Gradle/AndroidX), UI gelap mengikuti `design/mockups/v2-mobile.png`,
Ompong Shield lewat `shouldInterceptRequest` + kosmetik CSS, tab/privat,
bookmark/riwayat/unduhan/pengaturan, dan userscript sebagai subset
ekstensi yang jujur. Build: `app/build.sh` → `dist/Ompong-0.1.0-android.apk`.
Unit test logika Shield: `app/run-tests.sh`.

Batas jujur: WebView sistem tidak mendukung ekstensi Chrome/Chrome Web
Store, jadi target ekstensi penuh (WebExtensions/ala Chrome) **belum**
tercapai di jalur ini; itu butuh spike GeckoView/Chromium dengan tukar
tambah APK/RAM awal lebih besar dan update mesin tanggung jawab Ompong.
Jangan klaim ekstensi Chrome bekerja di Android 0.1.0.

Batas privat yang diakui: WebView hanya punya satu CookieManager dan satu
WebStorage global. Selama tab privat terbuka cookie berbagi dengan tab
biasa; DOM storage (localStorage/IndexedDB, `setDomStorageEnabled(true)`)
juga berbagi antara tab privat dan tab biasa dan TIDAK dibersihkan saat
tab privat terakhir ditutup (yang dibersihkan hanya cookie sesi/host
privat + cache) — data DOM storage dari sesi privat bisa menetap dan
terbaca tab biasa. Jadi "sesi privat bersih" hanya benar untuk
cookie/riwayat/cache, bukan DOM storage. Isolasi penuh butuh
multi-profile AndroidX WebKit/GeckoView (belum ada).

Uji wajib berikutnya di perangkat RAM terbatas kelas menengah-bawah milik
Bos (Tecno Spark 10 Pro, Android 13, arm64) — emulator x86_64 hanya
membuktikan jalur kode yang sama, bukan perangkat Bos.
