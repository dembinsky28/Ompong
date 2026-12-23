OMPONG BROWSER 0.1.0 - PAKET UJI WINDOWS x64
============================================

Ini build uji pertama, belum rilis final dan belum code-signed.
Windows SmartScreen mungkin memperingatkan karena belum ada tanda tangan
penerbit. Periksa SHA-256 di SHA256SUMS sebelum menjalankan.

SYARAT
- Windows 10/11 64-bit.
- Microsoft Edge WebView2 Runtime versi cukup baru (sudah ada di
  Windows 11; di Windows 10 biasanya terpasang bersama Edge). Fitur
  ekstensi butuh runtime yang mendukung ICoreWebView2Profile7; bila
  runtime terlalu tua, aplikasi menyatakannya di Pengaturan -> Ekstensi.
  Bila runtime belum ada, unduh "Evergreen Bootstrapper" dari Microsoft.
- WebView2Loader.dll harus tetap satu folder dengan Ompong.exe.

CARA JALAN
1. Ekstrak folder ini ke folder biasa, misalnya Desktop\Ompong.
2. Klik dua kali Ompong.exe.
3. Data pengguna disimpan di %LOCALAPPDATA%\Ompong\ (pengaturan, sesi,
   data WebView2, ekstensi .crx hasil ekstrak, dan ompong.log).
4. Opsional: Ompong.exe <url-atau-path-berkas> membuka alamat itu saat
   mulai; Ompong.exe ompong://ekstensi membuka Pengaturan -> Ekstensi.

DAFTAR UJI (tolong catat hasil + screenshot bila ada yang aneh)
1. Beranda: bulan bercelah bercahaya, gradasi langit tanpa pita, palem,
   perahu, pantulan air, placeholder "Cari di web atau ketik alamat",
   tombol cari gradien, tile shortcut berlogo tampil rapi?
2. Navigasi: ketik alamat situs, Enter; back/forward/reload jalan?
3. Tab: tab baru, ganti tab, tutup tab, banyak tab (20+) tetap ringan?
4. RAM: buka Task Manager, catat RAM Ompong saat beranda, 1 tab,
   10 tab, dan setelah tab lama ditinggal (tab tidur).
5. Shield: buka situs beriklan, panel Shield, jumlah diblokir masuk akal?
   YouTube/Spotify: iklan display/overlay berkurang? Catat apa yang lolos.
6. Ekstensi: buka Pengaturan -> Ekstensi (atau ikon puzzle di toolbar).
   - Pasang berkas .crx: tanda tangan CRX3 diverifikasi dulu, lalu dialog
     izin menampilkan semua izin manifest; setujui untuk memasang.
   - Pasang folder unpacked: pilih folder berisi manifest.json, dialog
     izin yang sama tampil sebelum pasang.
   - Daftar ekstensi profil tampil; saklar mengaktifkan/menonaktifkan,
     tombol Hapus menghapus dari profil. Catat apakah ekstensi benar
     berjalan di halaman (mis. pemblokir iklan benar memblokir).
   - Pasang langsung dari halaman Chrome Web Store BELUM bisa: unduh
     berkas .crx-nya dulu, lalu pasang lewat menu di atas.
   - Ikon/popup/badge ekstensi di toolbar BELUM ditampilkan shell;
     yang berjalan adalah mesin ekstensinya di profil WebView2.
7. Unduhan: unduh berkas, jeda/lanjut, folder tujuan benar?
8. Privat: tab/jendela privat tidak meninggalkan riwayat? Ekstensi tidak
   dipasang ke profil privat.
9. Pengaturan: tema, DNS, pencarian, Shield tersimpan setelah restart?
10. Restore sesi: tutup lalu buka lagi, tab kembali tanpa memuat semua?

STATUS BUKTI (jujur, per 23 Desember 2026)
- Beranda native terbukti tampil di Wine 9 (screenshot bukti), tetapi
  Wine BUKAN Windows asli dan font-nya pengganti.
- Mesin WebView2 BELUM terbukti memuat halaman di lingkungan uji kami:
  tanpa runtime gagal 0x80070002; dengan Fixed Version Runtime
  144.0.3719.93 di Wine 9 gagal 0x80000003 (runtime modern tidak jalan
  di Wine kami; installer resmi 32-bit juga tidak bisa jalan karena
  Wine kami tanpa dukungan 32-bit). Karena itu navigasi, Shield di
  situs nyata, unduhan, privat, dan ekstensi di atas BELUM terbukti
  runtime sampai diuji di Windows asli Bos. Kode host ekstensi sudah
  terpasang dan teruji unit (validator manifest/CRX/dialog izin),
  tetapi AddBrowserExtension belum pernah berhasil dieksekusi.
- Bila ada kegagalan mesin/ekstensi, %LOCALAPPDATA%\Ompong\ompong.log
  mencatat error persisnya; lampirkan isinya saat melapor.

CARA LAPOR BUG
Kirim screenshot + langkah persis + versi Windows + apa yang diharapkan
vs yang terjadi. Jangan kirim kata sandi/data pribadi.

CATATAN JUJUR
- Belum code-signed; SmartScreen bisa muncul.
- Iklan yang menyatu dengan stream YouTube/Spotify tidak dijanjikan hilang.
- Belum ada jalur update tepercaya (belum code-signed).
- Ompong dikembangkan dari konsep Madify dan Brave Shields; bukan fork
  resmi dan bukan afiliasi Madify/Brave/Microsoft/Google.
