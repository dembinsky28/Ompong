OMPONG BROWSER 0.1.0 — SHELL LINUX (PAKET UJI)
==============================================

APA INI
-------
Shell browser Linux Ompong: biner Rust kecil (di bawah 1 MB) yang
menjalankan mesin Chromium di komputer Anda lewat CDP, menerapkan Ompong
Shield (daftar filter tertanam: 236 aturan jaringan, 28 kosmetik,
2 scriptlet), menyimpan profil (bookmark, riwayat, pengaturan, unduhan,
ekstensi), dan menampilkan UI gelap Ompong (tab, address bar pill,
memory pill, panel Shield) di 127.0.0.1 dengan token sesi.

Jujur soal mesin: ini BUKAN CEF dan BUKAN WebKitGTK. Jendela shell dibuka
di browser yang sudah ada; konten tab adalah frame dari mesin Chromium
yang dikendalikan shell, klik/ketik/scroll diteruskan ke mesin.

SYARAT
------
- Linux x86_64.
- Mesin Chromium salah satu: chromium, google-chrome, brave-browser di
  PATH; atau folder engine/ di samping biner; atau set
  OMPONG_CHROMIUM=/path/ke/chromium. Paket ini tidak membundel mesin
  (ukurannya ratusan MB) — itu keputusan sadar, bukan lupa.

CARA JALAN
----------
  ./install.sh             # pasang launcher desktop (Exec/Icon absolut ke
                           # folder ekstrak ini) ke folder aplikasi pengguna;
                           # ompong.desktop bawaan paket hanya template
  ./jalankan.sh            # jalan + buka jendela shell otomatis
  ./ompong                 # jalan, cetak OMPONG_URL=... untuk dibuka manual
  ./ompong --profile DIR   # profil khusus (default ~/.local/share/ompong)
  ./ompong --url URL       # buka URL tertentu saat mulai
  ./ompong --help

Di kontainer/root tambahkan --no-sandbox (sandbox mesin tidak jalan di
sana). Berhenti dengan Ctrl+C.
Di jaringan ber-proxy: OMPONG_PROXY=host:port (atau skema://host:port,
tanpa kredensial agar tidak bocor lewat cmdline mesin; proxy
terautentikasi ditangani forwarder lokal di depan Ompong).

YANG BISA DIUJI MANUAL
----------------------
1. Beranda mockup v2: wallpaper senja laut + bulan bercelah, jam besar,
   sapaan + tanggal Indonesia, pill pencarian, shortcut berlabel
   (YouTube/Google/Wikipedia/Tambah), pill Tab privat + Wallpaper
   (Senja/Malam/Fajar, tersimpan di profil).
2. Address bar: ketik domain, kata kunci (jadi pencarian), http://
   (naik ke https:// kecuali localhost), ompong://settings dsb.
3. Tab: tambah/tutup/pindah, tab privat (menu ⋯) — privat tidak masuk
   riwayat.
4. Back/forward/reload, klik tautan, ketik di formulir, scroll.
5. Bintang bookmark + bar bookmark; halaman ompong://bookmarks,
   ompong://history, ompong://downloads, ompong://settings.
6. Ompong Shield: buka situs beriklan, klik ikon perisai — penghitung,
   rincian per kategori, daftar URL+aturan yang diblokir, saklar per
   situs. Daftar bawaan bukan EasyList lengkap; iklan first-party yang
   menyatu dengan stream (mis. sebagian iklan video) tidak dijanjikan
   hilang.
7. Unduhan: unduh berkas, lihat progres di ompong://downloads.
8. Ekstensi: ompong://extensions -> pasang folder contoh-ekstensi/ di
   paket ini, buka halaman http://127.0.0.1 apa pun — penanda hijau
   muncul, badge "7" di toolbar, klik ubin ekstensi untuk popup.
   Subset persis: unpacked MV3/MV2, content script (matches+js), popup
   action, badge, chrome.storage.local, runtime.sendMessage
   popup<->content script, tabs.query tab aktif. Belum: service
   worker/background, declarativeNetRequest, webRequest, scripting API,
   pasang langsung dari Chrome Web Store.
   Content script berjalan di isolated world per-ekstensi, terpisah
   dari JS halaman dan dari ekstensi lain.
9. Memory pill di toolbar: total PSS mesin + RSS shell dari /proc.

UJI OTOMATIS (73 pemeriksaan, fixture lokal, tanpa jaringan luar)
----------------------------------------------------------------
  python3 uji/e2e.py ./ompong
Butuh Python 3 dan mesin Chromium (di lingkungan uji: chrome-headless-
shell dari cache Playwright juga terdeteksi). Keluar 0 bila semua lulus.

Uji situs HTTPS nyata (butuh jaringan luar, terpisah dari E2E fixture):
  python3 uji/real_https.py ./ompong
Default membuka https://example.com/ dan
https://id.wikipedia.org/wiki/Indonesia, memeriksa URL akhir https,
judul/H1 dokumen, dan statistik Shield; hasil dicetak persis.
YouTube/Spotify tidak termasuk uji ini dan tidak diklaim teruji.

INTEGRITAS
----------
SHA256SUMS berisi hash semua berkas paket; periksa dengan:
  sha256sum -c SHA256SUMS

CATATAN KEAMANAN
----------------
UI shell hanya mendengar di 127.0.0.1 dan mewajibkan token sesi acak.
Token ekstensi per-ekstensi: token satu ekstensi hanya sah untuk berkas
dan storage/API ekstensi itu sendiri, dan berkas ekstensi wajib di dalam
folder ekstensinya (path absolut/double-slash/.. /symlink keluar ditolak
403) — regresi re-audit Seno temuan 1-2, teruji di E2E paket ini.
Content script berjalan di isolated world CDP terpisah dari JS halaman:
halaman yang cocok match pattern tidak bisa membaca token ekstensi,
shim chrome.*, atau __ompongDeliver dari main world-nya (regresi E2E).
Pesan postMessage ke listener ekstensi hanya diterima dari origin
shell sendiri (penjaga origin).
Profil (termasuk cookie mesin) ada di folder profil; jangan bagikan.
