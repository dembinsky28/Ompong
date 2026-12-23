# Ompong — Linux

Status: shell Linux nyata pertama jadi dan teruji fixture (2026-12-23).
Kode `crates/ompong-linux`, skrip/uji/bukti di `platform/linux/app/`
(baca README di sana untuk arsitektur dan batas jujurnya).

Ringkas: biner Rust mengendalikan mesin Chromium sistem lewat CDP pipe
(bukan CEF, bukan WebKitGTK — WebKitGTK tidak mendukung ekstensi Chrome),
UI gelap v2 di loopback bertoken, Ompong Shield lewat intersepsi Fetch
dengan daftar filter tertanam, profil persisten, tab privat, unduhan,
dan runtime ekstensi unpacked subset (content script isolated world/
popup/badge/storage/pesan). E2E fixture 73/73, beranda mockup v2 (wallpaper senja laut/bulan
bercelah), screenshot di `app/evidence/`, launcher lewat `app/install.sh`
(Exec/Icon absolut folder ekstrak),
paket `dist/Ompong-0.1.0-linux-x64.tar.gz` (mesin tidak dibundel).

Gerbang rilis yang masih terbuka: jendela native/CEF, mesin headed
Wayland/X11 teruji, ekstensi nyata Chrome Web Store, pemblokiran situs
nyata YouTube/Spotify dari shell ini, packaging AppImage/Flatpak/deb,
RAM 10+ tab dan kecepatan tambalan Chromium.

Core bersama ada di `crates/ompong-core/` dan sudah teruji di Linux.
