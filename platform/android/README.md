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

Uji wajib berikutnya di perangkat RAM terbatas kelas menengah-bawah milik
Bos (Tecno Spark 10 Pro, Android 13, arm64) — emulator x86_64 hanya
membuktikan jalur kode yang sama, bukan perangkat Bos.
