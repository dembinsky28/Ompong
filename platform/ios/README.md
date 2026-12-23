# Ompong — iOS

Status: fondasi sumber SwiftUI/WKWebView di `OmpongApp/` + Safari Web
Extension subset; runtime BELUM terbukti tanpa Mac/Xcode — lihat
`README-uji.md`. Belum ada aplikasi iOS yang jadi; jangan klaim sebaliknya.

Mesin: WKWebView (wajib App Store di luar pengecualian wilayah). Ekstensi
Chrome tidak bisa berjalan apa adanya; sediakan konverter subset Safari Web
Extension plus content blocker/userscript, dan nyatakan batasnya terang-
terangan. Tidak ada klaim "100% ekstensi jalan" untuk iOS.
Spike wajib: entitlement browser default, content rule list, hasil konversi
ekstensi contoh, batas memori iOS untuk tab banyak.

Core bersama ada di `crates/ompong-core/` dan sudah teruji di Linux.
