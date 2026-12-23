# Shield situs nyata — 2026-12-23

Data mentah: `shield-real-2026-12-23.json` di folder ini.
Perintah:

```bash
node tests/shield-real.mjs --settle 20000 \
  --out benchmarks/results/shield-real-2026-12-23.json \
  https://www.youtube.com/ https://open.spotify.com/ \
  https://www.kompas.com/ https://www.detik.com/ https://www.tribunnews.com/
```

Metode: Chromium headless (mesin yang sama dengan Ompong Linux), tanpa login,
profil segar, jendela 1400×900. Semua permintaan dicegat CDP Fetch selama
20 detik setelah navigasi sambil scroll bertahap ke bawah halaman; keputusan
blokir/izin dari Rust core `ompong-tools shield-check` mode standard dengan
`assets/filters/ompong-default.txt` (236 aturan jaringan); yang diblokir
digagalkan `BlockedByClient`. Jaringan VM lewat proxy egress; CA proxy diimpor
ke NSS DB profil uji agar verifikasi TLS tetap berjalan.

## Hasil per situs

| Situs | Judul halaman yang diterima | Permintaan dicegat | Diblokir | Kategori |
|---|---|---:|---:|---|
| youtube.com | YouTube | 140 | 2 | ads 2 |
| open.spotify.com | Spotify - Web Player… | 115 | 1 | trackers 1 |
| kompas.com | Berita Terkini Hari Ini… - Kompas.com | 320 | 34 (26 URL unik) | ads 26, trackers 7, social 1 |
| detik.com | detikcom - Informasi Berita Terkini… | 223 | 12 (4 URL unik) | ads 2, trackers 10 |
| tribunnews.com | **Akses ditolak - TribunNews.com** | 14 | 1 | trackers 1 |

Contoh yang diblokir (aturan yang kena):

- YouTube: `googleads.g.doubleclick.net/pagead/id` dan
  `static.doubleclick.net/instream/ad_status.js` — `||doubleclick.net^`.
- Spotify: `o22381.ingest.sentry.io/.../envelope/` —
  `||sentry.io^$third-party`. Tidak ada permintaan iklan yang teramati pada
  kunjungan tanpa login dan tanpa pemutaran ini.
- Kompas: `securepubads.g.doubleclick.net/tag/js/gpt.js` (5×),
  `fastlane.rubiconproject.com/a/api/fastlane.json?...` (13×, lelang
  header-bidding), `pagead2.googlesyndication.com/...` (2×),
  `www.googletagmanager.com/gtm.js` (6×), `connect.facebook.net/fbevents.js`,
  `a.teads.tv`, `rtb.openx.net`, `htlb.casalemedia.com`,
  `js-sec.indexww.com`, `kompasindonesia.api.useinsider.com`.
- Detik: `micro.rubiconproject.com/prebid/dynamic/11530.js`,
  `securepubads.g.doubleclick.net/tag/js/gpt.js`, dan
  `www.googletagmanager.com/gtm.js` yang sama diminta 10× (karena itu
  12 blokir = hanya 4 URL unik).
- Tribunnews: halaman yang diterima adalah halaman penolakan bot
  ("Akses ditolak"), bukan beranda berita; angka 14/1 tidak mewakili
  kunjungan manusia normal dan tidak boleh dikutip sebagai cakupan Shield
  di Tribunnews.

## Yang lolos (celah cakupan daftar saat ini)

Di Kompas, host yang tampak terkait iklan/pertukaran iklan tetapi **tidak**
ada di daftar bawaan sehingga diizinkan, antara lain
`exchange.pstudio.tadex.id` (11 permintaan), `aladdin.genieesspv.jp` (10),
`krk2.kargo.com` (9), dan `fundingchoicesmessages.google.com` (13, pesan
consent Google). Daftar bawaan 236 aturan memang jauh lebih kecil dari
EasyList/uBlock; hasil ini menunjukkan pemblokiran jaringan iklan besar
(DoubleClick, Rubicon, OpenX, Teads, Casale, Index Exchange, GTM) bekerja,
bukan bahwa semua iklan/pelacak hilang.

## Batas

- Hanya permintaan jaringan yang terpisah sebagai request sendiri yang bisa
  diblokir cara ini. Iklan first-party/SSAI yang menyatu dengan stream
  audio/video YouTube/Spotify (disajikan dari domain layanan yang sama,
  mis. `googlevideo.com` yang diizinkan 6 permintaan di uji ini) tidak
  terpisah dan **tidak dibuktikan hilang** oleh uji ini.
- Tanpa login dan tanpa memutar video/lagu: iklan pre-roll/mid-roll saat
  pemutaran tidak teruji. Klaim "iklan YouTube/Spotify hilang" belum boleh
  dipakai dari data ini.
- Hasil bergantung halaman yang disajikan saat itu (wilayah IP proxy,
  A/B test, consent wall, rotasi iklan, deteksi bot seperti Tribunnews).
  Angka bukan janji untuk kunjungan lain.
- Cosmetic/scriptlet Shield tidak diuji di sini; hanya aturan jaringan.
- Permintaan setelah jendela 20 detik tidak terhitung.
