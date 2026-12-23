# Ompong — macOS

Status: fondasi sumber Swift/WKWebView di `OmpongApp/` + struktur `.app`
(placeholder) di `dist/Ompong-0.1.0-macos-placeholder.zip`;
runtime BELUM terbukti tanpa Mac/Xcode — lihat `README-uji.md`. Belum ada aplikasi macOS
yang jadi; jangan klaim sebaliknya. Struktur proyek Xcode ada di
`OmpongApp/project.yml` (XcodeGen) di samping `Package.swift`/`build-app.sh`;
ketiganya wajib Mac + Xcode untuk kompilasi dan jalan.

Engine adapter: CEF Chrome-style / shell Chromium, dipilih agar ekstensi
Chrome bisa dipasang langsung lewat lapisan Chrome. WKWebView tidak dipilih
karena tidak mendukung ekstensi Chrome. Tukar tambah: disk terpasang ratusan
MB dan RAM di atas webview sistem; update keamanan mesin menjadi tanggung
jawab Ompong.
Spike wajib (gerbang rilis): ukuran terpasang, RAM idle/10 tab, ekstensi
nyata, notarization, sandbox, tab governor di atas CEF.

Core bersama ada di `crates/ompong-core/` dan sudah teruji di Linux.
