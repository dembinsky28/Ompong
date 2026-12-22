# Ompong — Android

Status: rencana shell + checklist spike. Belum ada aplikasi Android yang jadi;
jangan klaim sebaliknya.

Engine adapter diputuskan spike antara jalur berbasis Chromium dan
GeckoView; targetnya ekstensi yang bisa dipasang langsung
(WebExtensions/ala Chrome). WebView sistem saja tidak mendukung ekstensi,
jadi bukan jalur utama. Tukar tambah: APK dan RAM awal lebih besar daripada
WebView sistem; update mesin tanggung jawab Ompong.
Uji wajib di perangkat RAM terbatas kelas menengah-bawah milik Bos, bukan
hanya emulator flagship.

Core bersama ada di `crates/ompong-core/` dan sudah teruji di Linux.
