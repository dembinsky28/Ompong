# Ompong — Linux

Status: rencana shell + checklist spike. Belum ada aplikasi Linux yang jadi;
jangan klaim sebaliknya.

Engine adapter: CEF Chrome-style / shell Chromium, dipilih agar ekstensi
Chrome bisa dipasang langsung lewat lapisan Chrome. Tukar tambah: disk
terpasang ratusan MB dan RAM di atas webview sistem; update keamanan mesin
menjadi tanggung jawab Ompong. WebKitGTK tidak dipilih karena tidak
mendukung ekstensi Chrome.
Spike wajib (gerbang rilis): ukuran terpasang, RAM idle/10 tab, ekstensi
nyata dari Chrome Web Store (popup/badge/opsi), Wayland/X11, packaging
(AppImage/Flatpak/deb), kecepatan mengikuti tambalan Chromium.

Core bersama ada di `crates/ompong-core/` dan sudah teruji di Linux.
