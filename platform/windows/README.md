# Ompong — Windows

Status: rencana shell + checklist spike. Belum ada aplikasi Windows yang jadi;
jangan klaim sebaliknya.

Mesin: WebView2 Evergreen + shell Rust native (Win32/Direct2D).
Ekstensi: MV3 Chrome Web Store dengan UI host buatan Ompong.
Spike wajib: tab discard/lazy restore 100/500, ekstensi MV3 nyata (popup/badge/opsi), DNS terenkripsi, DRM/banking, lag jaringan vs Madify.

Core bersama ada di `crates/ompong-core/` dan sudah teruji di Linux.
