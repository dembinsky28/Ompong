# Ompong Browser — Dokumen Rancangan Produk

> Status: fondasi rancangan + core teruji. Belum ada aplikasi browser jadi.
> Semua angka performa adalah **target** sampai benchmark membuktikannya.

**Tagline:** Ringan di RAM. Tertutup untuk pelacak.

## 1. Masalah dan janji

Browser populer berat di laptop RAM kecil, penuh promosi/telemetri, dan tab
banyak membuat komputer tersendat. Madify membuktikan shell Rust native +
WebView2 bisa sangat kecil, tetapi pengguna melaporkan lag jaringan, verifikasi
ekstensi dan peringatan izinnya belum lengkap, data lokalnya teks biasa, dan ia
hanya Windows.

Janji Ompong yang jujur dan terukur:

> Browser kecil untuk tab sangat banyak: tab yang tidak dipakai ditidurkan
> lalu dikeluarkan dari RAM, iklan dan pelacak diblokir sejak awal, ekstensi
> Chrome Web Store dipasang langsung dengan izin yang ditampilkan utuh, tanpa
> akun wajib dan tanpa telemetri buatan Ompong.

Klaim terlarang sampai terbukti: "paling ringan dari browser mana pun",
"semua ekstensi Chrome pasti jalan", "anonim total", "500 tab hidup di RAM
kecil", "telemetri nol mutlak" (WebView2/Windows tetap punya diagnostik
Microsoft), dan "semua iklan YouTube/Spotify hilang" (iklan
first-party/SSAI yang menyatu dengan stream tidak selalu bisa dipisah).

## 2. Pengguna dan prioritas

Pengguna umum Windows/Linux/macOS/Android/iOS dengan laptop/HP RAM terbatas
dan tab sangat banyak. Prioritas berurutan: (1) ringan dan cepat, (2) ekstensi
bisa dipasang dan dipakai, (3) privasi/keamanan data, (4) tampilan bersih
seperti Madify dengan identitas Ompong sendiri. Tanpa VPN bawaan; pengguna
yang butuh VPN dapat memasang ekstensi VPN pilihannya sendiri.

## 3. Keputusan arsitektur per OS

Satu core Rust bersama dengan **engine adapter per OS**, dipilih demi
prioritas ekstensi bisa dipasang langsung:

| OS | Engine adapter | Ekstensi yang dijanjikan jujur | Catatan |
|---|---|---|---|
| Windows | WebView2 Evergreen + shell Rust native | MV3 dari Chrome Web Store, UI host buatan Ompong (toolbar, popup, badge, opsi, izin) | Paritas API per ekstensi dibuktikan matriks uji |
| Linux | CEF Chrome-style / shell Chromium | Ekstensi Chrome lewat lapisan Chrome; dibuktikan per ekstensi | Disk terpasang ratusan MB, RAM di atas webview sistem; update mesin tanggung jawab Ompong |
| macOS | CEF Chrome-style / shell Chromium | Ekstensi Chrome lewat lapisan Chrome; dibuktikan per ekstensi | Sama seperti Linux, plus notarization/sandbox |
| Android | Berbasis Chromium atau GeckoView — diputuskan spike | Target WebExtensions/ekstensi ala Chrome yang bisa dipasang; WebView sistem saja tidak cukup | APK dan RAM awal lebih besar; uji di perangkat RAM terbatas Bos |
| iOS | WKWebView (wajib App Store di luar pengecualian wilayah) + konverter Safari Web Extension | Hanya subset hasil konversi; **bukan** ekstensi Chrome apa adanya | Jangan pernah dijanjikan sebaliknya |

Tukar tambah CEF/Chromium dinyatakan terang-terangan: keringanan disk/RAM
khas webview sistem hilang di Linux/macOS; yang menjaga RAM adalah tab
governor, shell native, dan anggaran proses. "Super ringan" di OS tersebut
adalah target benchmark dengan gerbang spike (ukuran terpasang, RAM
idle/10 tab, ekstensi nyata, kecepatan rilis tambalan mesin), bukan janji.
Tidak ada klaim "100% ekstensi jalan" di OS mana pun sebelum matriks
kompatibilitas membuktikannya.

Detail dan bukti platform: [arsitektur-performa-jaringan.md](arsitektur-performa-jaringan.md).

## 4. Anti-lag jaringan (pelajaran dari Madify)

Hipotesis lag Madify yang wajib diuji, bukan vonis: handler
`WebResourceRequested` memblokir request sampai selesai di thread UI (IPC per
permintaan), filter domain, script suntikan berinterval, DNS bawaan sistem,
cache 100 MB yang cepat terbuang, suspend 30 detik yang agresif, dan
process-per-site.

Desain Ompong:

- Pemblokiran deklaratif/native di mesin (tracking prevention Strict +
  declarative rules), bukan IPC per request ke host.
- Tidak ada script suntikan berinterval di semua halaman.
- DNS terenkripsi teruji per platform; penyedia melihat nama domain dan itu
  dinyatakan ke pengguna.
- Cache disk berukuran terukur (bawaan 256 MB, dapat dipilih), bukan sekecil
  mungkin sampai situs memuat ulang terus.
- HTTP/3/QUIC dan preconnect hanya same-site setelah gestur pengguna;
  tidak ada preconnect pihak ketiga, tidak ada saran pencarian daring.
- Tab governor: maksimal 8 renderer hidup (mode Hemat), suspend 30 detik,
  discard 10 menit, restore sesi lazy, anggaran RAM lunak 900 MB.
- Anggaran proses ekstensi: RAM per ekstensi terlihat, ekstensi boros
  ditidurkan/diperingatkan.

## 4b. Ompong Shield

Pemblokir bawaan seperti Brave Shields, engine orisinal di
`crates/ompong-core/src/shield.rs`: parser subset aman EasyList/AdGuard
(domain anchor, path, pengecualian, opsi third-party/tipe/domain/important,
kosmetik, scriptlet registry internal), indeks domain hash, pengaturan per
situs (mode standar/agresif, cookie pihak ketiga, fingerprint, HTTPS,
script, embed sosial), penghitung per tab untuk badge/panel. Daftar bawaan
`assets/filters/ompong-default.txt` adalah kurasi sendiri dan masih daftar
awal. Detail, lisensi daftar eksternal, dan matriks uji situs nyata:
[ompong-shield.md](ompong-shield.md).

## 5. Anggaran target vs Madify

Target untuk dibuktikan dengan benchmark adil (mesin sama, profil segar,
snapshot situs lokal, 5 pengulangan, median + rentang):

| Skenario | Target Ompong |
|---|---:|
| Installer Windows (WebView2 sudah ada) | ≤ 5 MB |
| Beranda native, belum ada tab web | 20–45 MB RAM |
| 10 tab mode Hemat | 550–900 MB |
| 50 tab mode Hemat | 0,9–1,5 GB |
| 100 tab mode Hemat | 1,0–1,7 GB |
| 500 tab lazy restore + mode Hemat | 1,1–2,0 GB |
| Cold start | p95 ≤ 1,5 detik |

Rencana benchmark: [../benchmarks/README.md](../benchmarks/README.md).

## 6. Sistem ekstensi

Alur: buka Chrome Web Store di Ompong → tombol "Pasang di Ompong" → unduh
CRX3 → verifikasi tanda tangan (RSA/ECDSA, signed_header_data, crx_id) →
dialog izin lengkap bahasa manusia (termasuk optional permissions dan izin
tidak dikenal) → pasang unpacked ke profil → toolbar/pin/popup/badge/opsi
buatan Ompong → update anti-downgrade, izin baru tidak dipasang diam-diam.

MV3 adalah jalur utama; MV2 ditolak jujur bila mesin tidak mendukung.
Native messaging hanya dengan persetujuan eksplisit per ekstensi.
Kompatibilitas dibuktikan matriks 50 kategori ekstensi:
[matriks-kompatibilitas-ekstensi.md](matriks-kompatibilitas-ekstensi.md).
Detail: [core-dan-ekstensi.md](core-dan-ekstensi.md).

## 7. Keamanan dan privasi

- Tracking prevention Strict, izin situs default tolak, HTTPS-only publik,
  sertifikat rusak tidak bisa dilewati diam-diam.
- Pencarian bawaan DuckDuckGo, saran daring mati, tanpa akun wajib,
  tanpa telemetri Ompong, daftar koneksi awal diterbitkan.
- Data lokal (riwayat, bookmark, sesi, pengaturan) terenkripsi, bukan JSON
  teks biasa; kunci dibungkus penyimpanan aman OS.
- Update bertanda tangan kriptografis + code signing per platform, bukan
  hanya SHA-256 dari sumber yang sama.
- Ekstensi tidak dimuat di mode privat secara bawaan.

## 8. Roadmap fase

1. **Fase 0 — Fondasi (dokumen ini):** rancangan, logo, mockup, core teruji,
   struktur repo, benchmark plan, matriks ekstensi.
2. **Fase 0.5 — Spike:** tab discard/lazy restore 100/500, ekstensi MV3 nyata
   di WebView2, DNS, DRM/banking/situs Indonesia, keputusan adapter Android (Chromium vs GeckoView) dan gerbang CEF Linux/macOS.
3. **Fase 1 — MVP Windows:** browser harian internal, gerbang benchmark dan
   privasi lulus.
4. **Fase 2 — Beta:** multi-jendela/profil, updater bertanda tangan, penguji
   terbatas; shell Linux/macOS (CEF), Android, dan iOS sesuai gerbang spike adapter.
5. **Fase 3 — Publik:** code signing, dokumentasi privasi, rilis bertahap.

## 9. Yang sudah terbukti dan belum

Terbukti di fondasi ini: core Rust (tab governor, manifest/izin ekstensi,
kebijakan privasi/jaringan, parser JSON) lulus unit test dan clippy di Linux;
logo/mockup dirender dan diperiksa visual. Belum terbukti: aplikasi Windows/
Linux/macOS/Android/iOS nyata, ekstensi nyata dari Chrome Web Store, benchmark
RAM/jaringan melawan Madify, DRM, dan code signing.
