# Ompong Shield

Perisai bawaan Ompong seperti Brave Shields: memblokir iklan, pelacak,
embed sosial, dan fingerprinting sejak awal, dengan panel per situs di
toolbar (ikon perisai + badge jumlah diblokir). Engine-nya orisinal Ompong
di `crates/ompong-core/src/shield.rs`; tidak menyalin kode Brave/uBlock.

[Panel Ompong Shield](../design/mockups/v2.html?view=shield)

## Batas jujur (baca dulu)

- **Tidak dijanjikan semua iklan YouTube/Spotify hilang.** Iklan
  first-party/SSAI (server-side ad insertion) yang menyatu dengan stream
  audio/video tidak selalu bisa dipisah oleh filter jaringan; memblokirnya
  paksa bisa memutus pemutaran. Shield berlapis dan hasil nyatanya
  ditentukan matriks uji situs nyata di bawah.
- Daftar bawaan `assets/filters/ompong-default.txt` adalah **daftar awal
  kurasi sendiri** (ratusan aturan), bukan EasyList lengkap. Cakupannya
  akan jauh lebih kecil daripada uBlock Origin sampai daftar eksternal
  berlisensi jelas diimpor dan diuji.
- Angka pada mockup panel (27 diblokir) adalah contoh tampilan, bukan
  hasil pengukuran.

## Arsitektur anti-lag

Madify terasa ngelag secara jaringan; Shield dirancang agar tidak
menambah lag:

1. **Indeks domain hash.** Aturan jaringan disimpan dalam hash map per
   domain. Lookup satu permintaan hanya memeriksa sufiks host-nya
   (`a.b.example.com` → `b.example.com` → `example.com`), bukan memindai
   seluruh daftar. Tes `lookup_scales_with_many_rules` menjaga regresi:
   50.000 aturan, 20.000 lookup, jauh di bawah batas longgar 5 detik.
2. **Keputusan native/deklaratif.** Di lapisan mesin, keputusan Shield
   diterjemahkan ke mekanisme native (tracking prevention WebView2,
   declarativeNetRequest/CEF, content blocker WKWebView) atau diperiksa
   di thread jaringan mesin. **Tidak ada IPC per permintaan ke host UI**
   dan **tidak ada script berinterval** di halaman.
3. **Cache keputusan.** Lapisan mesin wajib meng-cache keputusan per
   (URL ternormalisasi termasuk path, tipe, situs, versi daftar, versi
   pengaturan) selama sesi; kunci tanpa path akan salah mengembalikan
   keputusan `/pagead/` untuk `/watch`. Invalidasi saat daftar/pengaturan
   berubah. Core menyediakan keputusan murni yang murah untuk di-cache.
4. **Kosmetik efisien.** Selector per domain digabung jadi satu stylesheet
   per halaman saat dokumen dibuat, bukan MutationObserver yang memindai
   DOM terus-menerus. Scriptlet hanya dari registry internal.
5. **Batas keras.** Maksimum 200.000 aturan, 16 MB per daftar, baris
   2.048 byte, selector 512 byte. Aturan rusak/berbahaya ditolak dan
   dilaporkan, bukan dijalankan.

## Sintaks yang didukung (subset aman)

| Bentuk | Contoh |
|---|---|
| Domain anchor | `\|\|doubleclick.net^` |
| Path | `\|\|youtube.com/pagead/` |
| Pengecualian | `@@\|\|ads.contoh.id/baik/` |
| Opsi | `$third-party`, `~third-party`, `script`, `image`, `stylesheet`, `xhr`, `media`, `document`, `font`, `subframe`, `domain=a.id\|~sub.a.id`, `important` |
| Kosmetik | `youtube.com##ytd-ad-slot-renderer`, `##.adsbygoogle` |
| Pengecualian kosmetik | `youtube.com#@#.banner-iklan` |
| Scriptlet registry | `youtube.com##+js(yt-ad-skip-guard)` |
| Kategori | komentar `! Category: ads\|trackers\|social\|fingerprinting\|other` |

Prioritas: pengecualian `important` > blokir `important` > pengecualian >
blokir. Opsi tak dikenal (`$redirect`, `$csp`, `$removeparam`, regex,
wildcard domain) **ditolak**, bukan diam-diam salah tafsir.

Scriptlet hanya boleh menyebut nama di registry internal
(`yt-ad-skip-guard`, `spotify-upsell-hide`, `fingerprint-noise`,
`social-embed-placeholder`); implementasinya kode Ompong di lapisan
mesin. Daftar filter tidak pernah bisa menyuntikkan kode sendiri.

## Pengaturan per situs

Panel perisai (seperti Brave Shields, tampilan Madify):

- Shield aktif/mati untuk situs ini;
- mode iklan & pelacak: mati / standar / agresif (agresif termasuk
  pelacak first-party dan kategori lain; standar membiarkan pelacak
  first-party situs itu sendiri untuk mengurangi kerusakan);
- cookie pihak ketiga diblokir/diizinkan;
- fingerprint: mati / standar / ketat (diacak);
- naikkan ke HTTPS;
- blokir script;
- embed sosial diblokir (diganti placeholder) / diizinkan;
- penghitung per tab: iklan, pelacak, sosial, fingerprinting, total
  (badge di ikon perisai).

## Lapisan YouTube dan Spotify

1. **Jaringan:** endpoint iklan/promosi yang terpisah dari stream
   (`youtube.com/pagead/`, `youtube.com/api/stats/ads`,
   `open.spotify.com/ads/`, jaringan iklan pihak ketiga). Stream
   `googlevideo.com/videoplayback` sengaja **tidak** diblokir.
2. **Kosmetik:** slot iklan, overlay, banner promosi, upsell Premium.
   Elemen player inti tidak disentuh agar pemutaran tidak rusak.
3. **Scriptlet registry:** `yt-ad-skip-guard` dan `spotify-upsell-hide`
   (implementasi lapisan mesin, wajib uji nyata dan tunduk pada ketentuan
   layanan situs; bila berisiko, fitur dimatikan, bukan dipaksakan).
4. **Yang tidak bisa dijanjikan:** iklan video/audio first-party yang
   disisipkan server ke dalam stream yang sama. Di sana Shield hanya
   bisa mengurangi overlay/promosi di sekitarnya.

## Lisensi daftar eksternal

Sebelum mengimpor daftar apa pun, lisensinya wajib dicatat dan dipatuhi:

| Sumber | Lisensi (periksa ulang saat impor) | Konsekuensi |
|---|---|---|
| EasyList / EasyPrivacy | Dual-license CC BY-SA 3.0 / GPLv3 | Atribusi + share-alike untuk daftar turunan |
| uBlock Origin filters | GPL-3.0 | Daftar turunan harus GPL; jangan campur ke daftar MIT tanpa pemisahan |
| Brave `adblock-rust` | MPL-2.0 | Boleh dipakai sebagai library dengan kewajiban MPL per berkas |
| AdGuard filters | GPL-3.0 / CC BY-SA (per daftar) | Periksa per daftar sebelum impor |

Daftar bawaan Ompong saat ini kurasi sendiri dan berlisensi proyek.
Impor daftar pengguna: pengguna memilih sendiri daftarnya; Ompong hanya
mem-parse subset aman di atas dan menampilkan aturan yang ditolak.

## Pembaruan daftar bertanda tangan (rencana)

- Manifest daftar: versi, URL, SHA-256, tanda tangan Ed25519 kunci
  offline proyek; anti-rollback versi.
- Unduh di latar dengan batas ukuran, parse di sandbox core, aturan
  ditolak dilaporkan; daftar lama tetap dipakai bila verifikasi gagal.
- Frekuensi wajar (mis. harian), dapat dimatikan; tidak ada telemetri
  pemakaian yang dikirim bersama pemeriksaan update.

## Matriks uji situs nyata dan gerbang klaim

Klaim "memblokir iklan YouTube/Spotify" hanya boleh dipakai setelah
matriks ini lulus di build nyata per OS:

| Situs | Yang diuji | Lulus bila |
|---|---|---|
| YouTube (beranda, watch, Shorts, live) | pre/mid-roll, overlay, banner, slot feed | dicatat apa adanya per jenis iklan; pemutaran, komentar, login tidak rusak |
| Spotify Web (free) | banner, upsell, iklan display, iklan audio | dicatat per jenis; pemutaran tidak putus |
| Berita Indonesia (5 situs) | iklan display, popunder, paywall meter | konten terbaca, tidak ada overlay sisa yang menutupi |
| Bank/pemerintah Indonesia | login, OTP, unduhan | tidak ada yang terblokir (false positive = gagal) |
| Google Workspace / Microsoft 365 | dokumen, rapat, lampiran | fungsi inti utuh |
| Situs dengan embed sosial | tombol share, embed video | placeholder jelas, klik memuat dengan sadar |

Setiap baris mencatat: tanggal, versi Shield/daftar, OS/mesin, jumlah
diblokir per kategori, kerusakan yang ditemukan, dan tangkapan layar.
False positive pada bank/pemerintah menghentikan rilis daftar itu.

## Status implementasi

- [x] Engine core Rust + tes (parser, prioritas, opsi, kosmetik,
  scriptlet registry, pengaturan per situs, penghitung, performa lookup,
  fixture YouTube/Spotify, daftar bawaan parse bersih, regresi audit Seno:
  anti-fraud bank hanya agresif, scriptlet global ditolak, daftar impor
  tanpa kategori aktif di standar, selector telanjang/public-suffix
  ditolak, same-site subdomain saudara, daftar penolakan dibatasi).
- [x] Daftar bawaan awal + panel UI mockup v2.
- [ ] Integrasi lapisan mesin per OS (WebView2/CEF/GeckoView/WKWebView).
- [ ] Implementasi scriptlet registry di mesin + uji ketentuan layanan.
- [ ] Update daftar bertanda tangan + impor daftar pengguna di UI.
- [ ] Matriks uji situs nyata di atas.
