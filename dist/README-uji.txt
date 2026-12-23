OMPONG BROWSER 0.1.0 — PAKET UJI SEMUA OS (STATUS JUJUR PER OS)
================================================================

Audit Seno awal 23 Des 2026: 52/100 TAHAN; re-audit Seno sesudah
perbaikan: 59/100, syarat "lolos audit bagus 100%" TIDAK terpenuhi
(docs/audit-seno-paket-0.1.0-reaudit.md). Temuan Critical+Important
Linux re-audit (traversal /ext/ + token ekstensi bersama) sudah
diperbaiki sesudah re-audit dan teruji regresi E2E paket 70/70;
gerbang lain re-audit (runtime Windows/Android asli, kompilasi
macOS/iOS, benchmark) masih terbuka. Label per OS wajib dibaca.
Bos bukan penguji pertama untuk yang sudah bisa dibuktikan di VM;
yang hanya bisa dibuktikan di perangkat Bos dinyatakan terang.

WINDOWS  Ompong-0.1.0-windows-x64.zip
  Terbukti: exe PE32+ GUI asli 833.536 B, ikon/metadata, Wine smoke
  beranda mockup v2 + halaman ekstensi tampil, host ekstensi WebView2
  (AddBrowserExtension + dialog izin + daftar/hapus) tertulis+unit test.
  Belum: runtime Windows/WebView2 asli (Wine gagal 0x80000003 dengan
  Fixed Runtime resmi), navigasi/Shield/unduhan/privat/ekstensi jalan
  di Windows Bos. Belum code-signed (SmartScreen mungkin muncul).

LINUX    Ompong-0.1.0-linux-x64.tar.gz
  Terbukti: shell Rust + Chromium CDP, beranda mockup v2, E2E fixture
  70/70 dari paket ekstrak (termasuk regresi keamanan ekstensi:
  /ext/<id>//etc/hostname 403, symlink keluar 403, impersonasi
  storage/berkas ekstensi lain 403, berkas/storage sendiri 200),
  Shield, tab privat, unduhan, ekstensi unpacked subset, persistensi,
  launcher install.sh (Exec/Icon absolut),
  HTTPS nyata example.com lulus di VM (lewat proxy egress + CA sementara).
  Syarat: Chromium/Chrome/Brave terpasang (mesin tidak dibundel).
  Belum: jendela native, Wikipedia selesai-muat di VM (timeout 60 dtk),
  pemblokiran YouTube/Spotify, benchmark.

ANDROID  Ompong-0.1.0-android.apk (+ README-uji-android.txt)
  Terbukti: APK debug signed, unit test 36/36, aapt2/apksigner lulus.
  Cleartext mati (kecuali localhost), mixed content ditolak, SSL tanpa
  opsi lanjut, cookie sesi privat dibersihkan saat privat terakhir tutup.
  Batas: DOM storage (localStorage/IndexedDB) privat berbagi dengan tab
  biasa dan tidak dibersihkan saat privat ditutup (lihat README Android).
  Belum: runtime apa pun (emulator tanpa KVM); HP Bos = pembuktian
  runtime pertama yang dinyatakan terang. Ekstensi Chrome tidak bisa.

macOS    Ompong-0.1.0-macos-placeholder.zip
  BUKAN aplikasi jalan: struktur .app + placeholder berlabel.
  Kode Swift WKWebView belum dikompilasi; wajib Mac.

iOS      Tidak ada artefak. Kode SwiftUI/WKWebView + Safari Web
  Extension subset di platform/ios/; wajib Mac/Xcode + Apple.

Hash semua artefak di SHA256SUMS. Detail: docs/bukti-fungsi.md,
docs/audit-seno-paket-0.1.0.md, dan
docs/audit-seno-paket-0.1.0-reaudit.md di repo.
