# Ompong — shell Linux (`platform/linux/app`)

Shell Linux nyata pertama Ompong Browser. Kode di `crates/ompong-linux`
(Rust, std-only + `ompong-core`), skrip dan uji di folder ini.

## Arsitektur (jujur)

- Biner Rust `ompong` (~0,9 MB) adalah shell: supervisor mesin, Shield,
  profil, dan server UI loopback bertoken sesi.
- Mesin: Chromium yang tersedia di sistem (`chromium`/`google-chrome`/
  `brave-browser`, `engine/` di samping biner, `$OMPONG_CHROMIUM`, atau
  chrome-headless-shell cache Playwright untuk uji), dikendalikan lewat
  CDP `--remote-debugging-pipe` (fd 3/4). **Bukan CEF, bukan WebKitGTK**
  (WebKitGTK tidak mendukung ekstensi Chrome; header GTK/WebKitGTK juga
  tidak terpasang di VM uji).
- UI shell gelap gaya mockup v2 dilayani di `127.0.0.1`; jendela dibuka
  browser yang ada (`--open`). Konten tab = frame screencast CDP tab
  aktif saja (hemat CPU/RAM), input mouse/keyboard/scroll diteruskan
  lewat CDP Input, viewport mengikuti ukuran area konten.
- Ompong Shield: intersepsi `Fetch` per permintaan, keputusan dari
  `ompong-core::shield` dengan daftar tertanam
  `assets/filters/ompong-default.txt` (236 jaringan/28 kosmetik/
  2 scriptlet), penghitung + panel per tab, saklar per situs, kosmetik
  dan scriptlet registry disuntikkan setelah load.
- Profil `~/.local/share/ompong` (atau `--profile`): `state.json`
  (bookmark, riwayat, pengaturan, unduhan, override Shield, ekstensi +
  storage), `engine/` (user-data-dir mesin), `downloads/`.
- Tab privat = browser context CDP terpisah, dibuang saat tab privat
  terakhir ditutup, tidak masuk riwayat.
- Ekstensi: runtime subset sendiri (mesin headless-shell tidak memuat
  ekstensi Chrome): unpacked MV3/MV2, content script matches+js di
  isolated world CDP (`ompong-ext`; token/shim/`__ompongDeliver` tidak
  terlihat JS main world halaman, satu world bersama antar-ekstensi),
  popup action, badge, `chrome.storage.local`,
  `runtime.sendMessage` popup↔content script, `tabs.query` tab aktif.
  Di luar subset dinyatakan di UI dan `crates/ompong-linux/src/ext.rs`.

## Build & jalan

```bash
platform/linux/app/build.sh          # cargo build --release -p ompong-linux
./target/release/ompong --open       # atau tanpa --open, buka OMPONG_URL manual
./target/release/ompong --help
```

## Uji

```bash
python3 platform/linux/app/tests/e2e.py            # 73 pemeriksaan fixture lokal
python3 platform/linux/app/tests/real_https.py     # situs HTTPS nyata (butuh jaringan)
cargo test -p ompong-linux -p ompong-core
python3 platform/linux/app/tests/shot.py URL evidence.png 1440 900 3
```

Bukti screenshot di `evidence/` (beranda, web+panel Shield, ekstensi).

## Paket

```bash
platform/linux/app/package.sh   # dist/Ompong-0.1.0-linux-x64.tar.gz + SHA256SUMS
```

Mesin Chromium tidak dibundel; syaratnya tertulis di `README-uji.txt`.

## Belum terbukti / batas

- Jendela native (GTK/CEF) belum ada; shell tampil di jendela browser lain.
- Mesin headed (chromium desktop/Wayland) belum diuji di VM ini — hanya
  chrome-headless-shell 160; jalur CDP sama, flag `--headless=new`
  ditambah untuk mesin non-shell.
- Pemblokiran situs nyata YouTube/Spotify belum diuji dari shell ini;
  fixture membuktikan mekanisme, bukan klaim situs. Navigasi HTTPS nyata
  diuji terpisah lewat `tests/real_https.py` (example.com + Wikipedia
  Indonesia); itu bukti muat halaman https, bukan bukti blokir iklan
  YouTube/Spotify.
- Ekstensi Chrome Web Store asli dan API di luar subset belum didukung.
- Packaging AppImage/Flatpak/deb belum; tar.gz + `install.sh` yang menulis
  `.desktop` benar (Exec/Icon absolut folder ekstrak) ke folder aplikasi
  pengguna; `ompong.desktop` di paket hanya template ber-placeholder.
