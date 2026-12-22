# Spesifikasi Desain Identitas dan UX — Ompong Browser

Status: arah terkunci pemimpin, **Arah A “Celah Perisai”**. Dokumen ini spesifikasi untuk pelaksana; bukan aset final. Semua angka logo di bawah dapat langsung dipakai untuk membuat SVG master.

Tagline resmi: **“Ringan di RAM. Tertutup untuk pelacak.”**

Karakter (revisi v2, 23 Desember 2026 — mockup krem presentasi v1 ditolak
Bos sebagai AI slop dan jauh dari Madify): **jendela browser full-bleed tema
gelap imersif** sekeluarga rasa Madify — tab pill, address bar pill panjang
berborder gradien tipis, bookmark bar tipis, beranda wallpaper layar penuh
dengan jam putih besar, sapaan+tanggal, search pill gelap, shortcut tile
gelap membulat, pill sudut bawah; settings sidebar kartu gelap + hero
gradien + kartu membulat. Identitas tetap orisinal Ompong: logo O bercelah
versi gradien biru→teal→hijau→kuning, wallpaper laut malam kepulauan
Indonesia (bulan bercelah seperti logo, pulau/palem siluet, perahu, pantulan
air), aksen teal-hijau. Tema terang adalah varian, bukan wajah utama;
palet kertas/petrol v1 hanya untuk brand sheet dan varian terang. Mockup
acuan: `design/mockups/v2.html` → `v2-home.png`, `v2-settings.png`,
`v2-mobile.png`, `v2-light.png`.

Dilarang mutlak: menyalin aset/logo/wallpaper/teks merek Madify; api,
gunung berapi, lava; halaman presentasi krem berjudul/penjelasan sebagai
mockup; emoji sebagai ikon; maskot gigi/mulut; ilustrasi generik AI; klaim
angka RAM/privasi yang tidak diukur.


## 1. Logo “Celah Perisai”

### 1.1 Gagasan dan batas tafsir

Huruf **O** tebal seperti cincin perisai, terpotong satu celah diagonal presisi di kanan atas (arah 45°/timur laut). Celah adalah satu-satunya keunikan bentuk: ia menandakan pintu yang tertutup bagi pelacak, bukan lubang, mata, mulut, atau huruf C. Karena itu:

- Celah hanya satu, di kanan atas, tidak ditambah titik, panah, daun, kunci, atau perisai literal.
- Lubang tengah tetap kosong. Jangan isi dengan titik/dot (akan terbaca mata/target).
- Segmen enamel teal pendek di sisi kanan bawah celah memberi warna merek tanpa mengubah siluet; dalam monokrom segmen itu menyatu dan bentuk tetap terbaca hanya dari celah.

### 1.2 Geometri master (ukuran tampil ≥32 px)

Kanvas/grid: `viewBox="0 0 512 512"`, grid konstruksi 4 unit, pusat tepat `(256, 256)`.

| Unsur | Angka master |
|---|---|
| Diameter luar O | 352 unit (jari-jari luar 176); tepi luar x/y 80–432 |
| Diameter lubang tengah | 208 unit (jari-jari dalam 104); tepi dalam x/y 152–360 |
| Ketebalan cincin (stroke) | 72 unit = 20,45% diameter luar |
| Jari-jari garis tengah (centerline) | 140 unit |
| Pusat celah | sudut −45° pada garis tengah, titik `(355, 157)` |
| Lebar celah | 56 unit, diukur tangensial (tegak lurus arah radial timur laut), kedua muka potong sejajar |
| Panjang potongan mask | 160 unit radial, cukup melewati ketebalan cincin 72 dengan margin di kedua sisi |
| Segmen enamel | busur garis tengah r=140 dari sudut −18° ke +18° (sisi kanan), stroke 72, ujung rata (*butt cap*), warna teal enamel |
| Jembatan petrol antara celah dan segmen enamel | ±15,5° busur (±38 unit garis tengah) — jangan dihilangkan |

Proporsi turunan yang wajib dipertahankan bila diskalakan: stroke/diameter luar = 0,2045; celah/diameter luar = 0,1591; lubang/diameter luar = 0,5909.

SVG master yang dapat langsung dipakai pelaksana (glyph transparan, tanpa ubin):

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" role="img" aria-label="Ompong Browser">
  <defs>
    <mask id="celah-ompong" maskUnits="userSpaceOnUse" x="0" y="0" width="512" height="512">
      <rect width="512" height="512" fill="#fff"/>
      <!-- potongan celah: lebar tangensial 56, panjang radial 160, pusat (355,157) -->
      <rect x="327" y="77" width="56" height="160" fill="#000"
            transform="rotate(45 355 157)"/>
    </mask>
  </defs>
  <g mask="url(#celah-ompong)" fill="none" stroke-width="72">
    <circle cx="256" cy="256" r="140" stroke="#0C2B2E"/>
    <!-- segmen enamel kanan: -18° s.d. +18° pada r=140 -->
    <path d="M389.1 212.7 A140 140 0 0 1 389.1 299.3"
          stroke="#0E7C6B" stroke-linecap="butt"/>
  </g>
</svg>
```

Catatan produksi: `id` mask harus unik per dokumen bila beberapa logo sehalaman. Untuk aset final, pelaksana boleh mengubah stroke+mask menjadi path terisi (*outlined*) asalkan hasil raster pada 16/32/512 px identik secara visual dengan angka di atas; jangan menggeser sudut celah demi “lebih dinamis”.

### 1.3 Varian ukuran kecil optis (16–24 px: favicon, tab, tray)

Master yang diperkecil mentah ke 16 px menghasilkan stroke 2,25 px dan celah 1,75 px — masih terbaca, tetapi untuk 16–24 px pakai varian optis yang diperbesar agar tidak berlumpur anti-alias:

| Unsur | Varian kecil (kanvas 512) | Pada 16 px |
|---|---|---|
| Diameter luar | 384 (r luar 192; tepi 64–448) | 12,0 px |
| Lubang tengah | 224 (r dalam 112) | 7,0 px |
| Stroke | 80 | 2,50 px |
| Garis tengah | r = 152 | — |
| Lebar celah | 64, pusat celah `(363.5, 148.5)` | 2,00 px |
| Mask celah | `rect x=331.5 y=68.5 width=64 height=160 rotate(45 363.5 148.5)` | — |
| Segmen enamel | busur r=152, −18° s.d. +18°: `M400.6 209.0 A152 152 0 0 1 400.6 303.0`, stroke 80 | — |

Aturan minimum mutlak pada hasil raster 16 px: celah ≥1,75 px (target 2,0 px), stroke ≥2,25 px, lubang tengah ≥6,5 px, dan tidak ada piksel jembatan petrol yang menutup celah. Bila platform memaksa satu aset untuk semua ukuran, pakai varian kecil untuk ≤24 px dan master untuk ≥32 px; jangan memakai varian kecil pada ukuran besar (terlalu gemuk).

### 1.4 Ubin aplikasi (app icon) dan latar

- Ubin: persegi 512×512, sudut membulat r=112 (21,875%) hanya bila platform tidak memotong sendiri; iOS/Android adaptif: serahkan persegi penuh dan biarkan sistem memotong.
- Isi ubin terang: latar kertas tulang `#F4F1E8`, glyph master apa adanya (diameter luar 352 = 68,75% kanvas, aman di dalam zona aman maskable 80%).
- Isi ubin gelap: latar `#0B1D1F`, cincin utama kertas tulang `#F4F1E8`, segmen enamel diganti aksen gelap `#35B79E` (teal `#0E7C6B` di atas `#0B1D1F` kontrasnya rendah; jangan dipakai di sana).
- Favicon/tab/tray: glyph transparan tanpa ubin (varian kecil). Di toolbar gelap gunakan versi gelap di atas, bukan filter invert otomatis.
- Jangan beri garis tepi, bayangan, kilau, atau gradien pada ubin.

### 1.5 Clearspace, ukuran minimum, lockup

- Satuan clearspace `x` = lebar celah master = 56 unit (10,94% kanvas). Ruang kosong minimum di semua sisi glyph/lockup: `1x`. Tidak ada teks, tepi jendela, atau ikon lain masuk ke zona ini.
- Ukuran minimum glyph: 16 px digital; 6 mm cetak. Di bawah itu jangan tampilkan logo — gunakan teks “Ompong” saja.
- Lockup horizontal (situs, README, tentang): glyph setinggi 64, jarak glyph–kata 20, kata “Ompong” 40 px/700, *letter-spacing* −0,02em, warna tinta petrol (terang) / kertas tulang (gelap). Tagline di bawah kata, 15 px/400, warna teks sekunder, jarak 4 dari garis dasar kata; tagline tidak pernah lebih lebar dari kata “Ompong Browser” bila keduanya tampil.
- Lockup vertikal (beranda, splash): glyph 96, jarak 24, kata 34/700 rata tengah, tagline 15/400 rata tengah, jarak kata–tagline 8.
- Nama produk ditulis “Ompong Browser” pada penyebutan pertama; “Ompong” saja sesudahnya. Jangan menulis “OMPONG” semua kapital pada lockup (terbaca berteriak dan merusak bentuk O).

### 1.6 Monokrom dan satu warna

- Monokrom terang: seluruh cincin termasuk segmen enamel menjadi `#0C2B2E` di atas `#F4F1E8`/putih.
- Monokrom gelap: seluruh cincin menjadi `#F4F1E8` di atas `#0B1D1F`/`#122A2D`/hitam.
- Monokrom murni (cetak/faks/stempel): hitam 100% di atas putih, atau putih di atas hitam. Celah dan lubang adalah putih kertas/latar, bukan warna kedua.
- Satu warna teal hanya untuk keadaan aktif/terpilih di dalam UI (mis. ikon toolbar saat panel privasi terbuka), bukan untuk logo utama.

### 1.7 Don'ts logo

Jangan: memutar glyph (celah harus tetap kanan atas); mencerminkan; meregangkan; mengubah ketebalan/celah di luar varian optis; menutup celah; menambah titik di tengah; memberi gradien, bayangan, garis luar, tekstur; menaruh di atas foto ramai tanpa bidang kertas/petrol polos; mewarnai ulang di luar palet; memakai emoji lingkaran/perisai sebagai pengganti; menempelkan gigi, mulut, mata, api, gunung, atau daun.

## 2. Warna dan token

Warna merek terkunci: kertas tulang `#F4F1E8`, tinta petrol `#0C2B2E`, teal enamel `#0E7C6B`; gelap `#0B1D1F` / `#122A2D`, aksen gelap `#35B79E`. Warna turunan di bawah hanya untuk kebutuhan semantik (teks sekunder, garis, bahaya, peringatan) dan dipilih tetap dalam keluarga petrol/kertas agar tidak menjadi palet generik.

### 2.1 Token tema terang

| Token | Nilai | Pakai |
|---|---|---|
| `--bg` | `#F4F1E8` | latar jendela/beranda |
| `--surface` | `#FBF9F3` | toolbar, panel, dialog |
| `--surface-raised` | `#FFFFFF` | kolom alamat, kartu, menu |
| `--surface-sunken` | `#ECE7DA` | tab tidak aktif, rel samping, sumur panel |
| `--text` | `#0C2B2E` | teks utama |
| `--text-secondary` | `#3E5A5C` | teks pendukung |
| `--text-muted` | `#5A6B6B` | metadata; hanya ≥12 px dan bukan satu-satunya penanda status |
| `--border` | `#D8D2C2` | garis pemisah 1 px |
| `--border-strong` | `#B9B29E` | tepi kolom/kartu yang harus terlihat |
| `--accent` | `#0E7C6B` | tautan, tombol utama, fokus, status aktif |
| `--accent-hover` | `#0A6557` | hover tombol utama |
| `--on-accent` | `#FFFFFF` | teks di atas aksen |
| `--accent-soft` | `#DDEEE8` | latar terpilih/aktif lembut |
| `--danger` | `#8A3B2E` | hapus, izin berisiko tinggi, galat |
| `--danger-soft` | `#F3E2DC` | latar peringatan bahaya |
| `--warning` | `#7A5A00` | izin perlu perhatian, RAM tinggi |
| `--warning-soft` | `#F1E7C8` | latar peringatan |
| `--focus-ring` | `#0E7C6B` | cincin fokus 2 px + offset 2 px |

### 2.2 Token tema gelap

| Token | Nilai | Pakai |
|---|---|---|
| `--bg` | `#0B1D1F` | latar jendela/beranda |
| `--surface` | `#122A2D` | toolbar, panel, dialog |
| `--surface-raised` | `#183639` | kolom alamat, kartu, menu |
| `--surface-sunken` | `#081517` | tab tidak aktif, rel samping |
| `--text` | `#F4F1E8` | teks utama |
| `--text-secondary` | `#C9D6D2` | teks pendukung |
| `--text-muted` | `#A8BCB8` | metadata |
| `--border` | `#27484B` | garis pemisah 1 px |
| `--border-strong` | `#3A5F62` | tepi yang harus terlihat |
| `--accent` | `#35B79E` | tautan, fokus, status aktif |
| `--accent-hover` | `#4CC7AE` | hover |
| `--on-accent` | `#0B1D1F` | teks di atas aksen gelap |
| `--accent-soft` | `#173F3A` | latar terpilih lembut |
| `--danger` | `#E8A598` | bahaya/galat |
| `--danger-soft` | `#3A2622` | latar bahaya |
| `--warning` | `#E5C15C` | peringatan |
| `--warning-soft` | `#38300F` | latar peringatan |
| `--focus-ring` | `#35B79E` | cincin fokus |

Tema mengikuti sistem secara bawaan; pilihan Terang/Gelap/Sistem di Pengaturan. Pergantian tema tidak boleh mengunduh aset atau memuat ulang tab.

### 2.3 Kontras terukur (WCAG, dihitung dari hex di atas)

| Pasangan | Rasio | Syarat |
|---|---|---|
| `#0C2B2E` di atas `#F4F1E8` | 13,28 : 1 | teks utama terang — lulus AAA |
| `#3E5A5C` di atas `#F4F1E8` | 6,59 : 1 | teks sekunder — lulus AA |
| `#5A6B6B` di atas `#F4F1E8` | 4,96 : 1 | metadata — lulus AA teks normal |
| `#0E7C6B` di atas `#F4F1E8` | 4,52 : 1 | tautan/aksen terang — lulus AA, jangan diperkecil di bawah 12 px |
| Putih di atas `#0E7C6B` | 5,10 : 1 | tombol utama terang — lulus AA |
| `#8A3B2E` / `#7A5A00` di atas `#F4F1E8` | 6,77 / 5,65 : 1 | bahaya/peringatan terang — lulus AA |
| `#F4F1E8` di atas `#0B1D1F` / `#122A2D` | 15,37 / 13,33 : 1 | teks utama gelap — lulus AAA |
| `#C9D6D2` di atas `#122A2D` | 10,06 : 1 | teks sekunder gelap — lulus AAA |
| `#A8BCB8` di atas `#0B1D1F` / `#122A2D` | 8,72 / 7,56 : 1 | metadata gelap — lulus AAA |
| `#35B79E` di atas `#0B1D1F` / `#122A2D` | 6,96 / 6,04 : 1 | aksen gelap — lulus AA |
| `#0B1D1F` di atas `#35B79E` | 6,96 : 1 | tombol utama gelap — lulus AA |
| `#E8A598` / `#E5C15C` di atas `#0B1D1F` | 8,49 / 10,01 : 1 | bahaya/peringatan gelap — lulus AAA |

Aturan: teks normal ≥4,5:1, teks besar (≥24 px atau ≥19 px tebal) dan ikon/komponen bermakna ≥3:1. Warna tidak pernah menjadi satu-satunya penanda status (lihat §6).

## 3. Tipografi native per OS (tanpa unduh font)

Alasan: font bawaan sistem = nol byte unduhan, nol kedip ganti font, dan sesuai janji ringan. Jangan membundel/mengunduh webfont untuk chrome UI.

| Platform | Keluarga UI | Monospace (URL mentah, angka RAM, kode) |
|---|---|---|
| Windows | `Segoe UI Variable Text`, cadangan `Segoe UI` | `Cascadia Mono`, cadangan `Consolas` |
| macOS / iOS | `-apple-system` (SF Pro) | `ui-monospace` (SF Mono) |
| Linux | `Cantarell`, `Ubuntu`, `Noto Sans`, `DejaVu Sans` (yang ada lebih dulu) | `ui-monospace`, `DejaVu Sans Mono` |
| Android | `Roboto` (sistem) | `Roboto Mono`, cadangan monospace sistem |

Tumpukan CSS acuan: `font-family: system-ui, "Segoe UI Variable Text", "Segoe UI", Roboto, Cantarell, Ubuntu, "Noto Sans", sans-serif;`

Skala (desktop / mobile), tinggi baris 1,45 untuk isi, 1,25 untuk judul:

| Peran | Ukuran/berat |
|---|---|
| Judul beranda | 28/700 desktop, 24/700 mobile |
| Judul panel/dialog | 17/650 |
| Judul bagian pengaturan | 15/650 |
| Isi & label | 13,5–14/400 desktop, 15–16/400 mobile |
| Teks tab & toolbar | 12,5–13/400; tab aktif 12,5–13/600 |
| Metadata/keterangan | 12/400 (batas bawah; jangan 10–11 px untuk teks bermakna) |
| Angka RAM/privasi | 13/600 monospace, angka tabular bila tersedia |

Hormati ukuran font sistem/pengguna: UI harus tetap utuh pada skala teks 200% (toolbar boleh membungkus ke baris kedua, bukan memotong label izin). Judul tab satu baris dengan elipsis; nama ekstensi dan teks izin tidak boleh terpotong tanpa cara melihat utuhnya.

## 4. Bentuk, jarak, gerak

- Radius: kolom alamat & tombol pil 999 (hanya kolom alamat dan tombol utama), kartu/dialog 12, panel 12, tab atas 10/10/0/0, tombol ikon 8, chip status 999, ubin ikon ekstensi 8.
- Jarak dasar kelipatan 4: 4/8/12/16/24/32. Padding panel 16, jarak antar kartu 12, margin halaman pengaturan 24 (desktop) / 16 (mobile).
- Garis: 1 px `--border`; pemisah kuat 1 px `--border-strong`. Bayangan hanya untuk menu/dialog yang melayang: `0 8px 24px rgb(12 43 46 / 0.16)` terang, `0 8px 24px rgb(0 0 0 / 0.45)` gelap. Tanpa bayangan pada kartu diam.
- Ikon UI: garis (*stroke*) 1,75 px pada grid 24, ujung membulat, satu warna `--text-secondary`, aktif `--accent`. Ikon digambar sebagai SVG vektor lokal; dilarang emoji, ikon font dari CDN, dan ikon berwarna-warni kecuali favicon situs/ikon ekstensi milik pihak ketiga.
- Gerak: 120–180 ms *ease-out* untuk menu/panel/tab tidur; tanpa animasi memantul, tanpa parallax. Hormati `prefers-reduced-motion`: semua transisi menjadi 0 ms kecuali indikator muat. Tab tidur tidak beranimasi terus-menerus (boros baterai dan mengganggu).
- Kepadatan: bawaan “Nyaman” (toolbar 44, tab 36). Opsi “Rapat” (toolbar 38, tab 32) untuk pengguna banyak tab; target klik tetap ≥24 px dan label tidak hilang.

## 5. Layout desktop

Kerangka umum (jendela ≥900 px lebar). Lebar isi pengaturan/panel dibatasi agar baris teks tidak terlalu panjang; area web selalu mengisi sisa ruang.

```text
┌──────────────────────────────────────────────────────────────┐
│ [tab aktif ×] [tab tidur ◐] [tab ×] [+]        [− □ ×]       │ 32–36
├──────────────────────────────────────────────────────────────┤
│ ‹ › ⟳ │ [gembok] alamat…                    │ [ekstensi…] [⋯]      │ 44
├──────────────────────────────────────────────────────────────┤
│                                                              │
│                        area web                              │
│                                                              │
└──────────────────────────────────────────────────────────────┘
```

(Ikon di sketsa hanya penanda posisi; hasil akhir memakai ikon garis SVG, bukan emoji.)

### 5.1 Toolbar dan ekstensi

- Urutan tetap kiri→kanan: Kembali, Maju, Muat ulang/Hentikan, kolom alamat (mengisi ruang, min 320 px sebelum ikon ekstensi dilipat), lalu zona ekstensi, lalu menu utama `⋯`.
- Ikon ekstensi: ubin 28×28 (target klik 32×32), ikon asli ekstensi 20×20 di tengah; lencana (*badge*) maksimum 4 karakter, latar `--danger` hanya untuk galat, selain itu petrol dengan teks kertas. Ekstensi yang disematkan tampil; sisanya di menu “Ekstensi” (ikon puzzle garis) dengan daftar nama + ikon, bukan hanya ikon.
- Klik kanan ikon ekstensi: menu berisi nama ekstensi, “Kelola ekstensi”, “Sematkan/Lepas sematan”, “Hapus dari Ompong…”. Tidak ada tindakan destruktif tanpa konfirmasi.
- Indikator identitas situs di kiri kolom alamat: gembok garis untuk HTTPS, gembok tercoret + teks “Tidak aman” untuk HTTP; klik membuka panel izin situs (kamera, mikrofon, lokasi, notifikasi, cookie pihak ketiga) dengan sakelar per izin.
- Kolom alamat menampilkan domain dengan `--text` penuh dan sisa URL `--text-muted`; saat fokus, URL utuh tampil dan terseleksi. Saran pencarian/riwayat: maks 8 baris, ikon garis membedakan pencarian vs riwayat vs bookmark, Enter membuka baris terpilih, Esc mengembalikan teks asal.
- Bila lebar <900 px: ikon ekstensi tak tersemat dilipat ke menu Ekstensi lebih dulu, lalu tombol Maju; kolom alamat tidak pernah <240 px dan label status keamanan tidak hilang.

### 5.2 Beranda (tab baru)

```text
                    ( glyph O 96 )
                       Ompong
          Ringan di RAM. Tertutup untuk pelacak.

          ┌────────────────────────────────────┐
          │  Cari atau ketik alamat…           │
          └────────────────────────────────────┘
           [Situs sering] [Situs sering] …  (maks 8, 4×2)

          Tab tidur: 12 · RAM terhemat terukur: — MB
          Pelacak diblokir sesi ini: 0
```

- Latar `--bg` polos, tanpa foto latar bawaan, tanpa kartu kaca, tanpa umpan berita. Lebar kolom cari 640 maks, tinggi 48, radius pil, fokus otomatis.
- Pintasan situs: ubin 72×84 (favicon 32 di bidang `--surface`, nama 12 px dua baris maks), dapat dihapus/diurutkan, kosong berarti bagian ini tidak tampil (bukan ubin contoh palsu).
- Strip status di bawah pintasan: dua angka nyata dari mesin (tab tidur dan pelacak diblokir sesi ini) + tautan “Lihat panel RAM & privasi”. Bila belum ada pengukuran, tampilkan “Belum diukur”, bukan angka contoh. Angka RAM terhemat hanya tampil bila benar diukur dari selisih sebelum/sesudah tidur; selain itu sembunyikan.
- Beranda harus tampil <100 ms dari cache lokal dan tidak melakukan permintaan jaringan apa pun sebelum pengguna mengetik (janji privasi terlihat dari perilaku, bukan slogan).

### 5.3 Pasang ekstensi dari Chrome Web Store (CWS)

Alur yang jujur terhadap batas kompatibilitas:

1. Pengguna membuka halaman ekstensi di CWS; tombol toko “Add to Chrome” tidak diubah/ditiru. Ompong menampilkan bilah tipis di bawah toolbar: ikon ekstensi, nama, dan tombol utama **“Tambahkan ke Ompong”** + tautan “Batal”. Bilah tidak menutupi isi halaman dan tidak muncul untuk ekstensi yang sudah terpasang (ganti teks “Sudah terpasang — Kelola”).
2. Klik tombol → dialog izin (§5.4). Tidak ada pemasangan senyap.
3. Setelah setuju: unduh, verifikasi tanda tangan/paket, pasang; kemajuan ditampilkan sebagai teks status (“Mengunduh…”, “Memverifikasi…”, “Memasang…”) dengan tombol Batal selama unduh. Galat menampilkan sebab manusiawi + kode teknis kecil monospace yang dapat disalin.
4. Selesai: pemberitahuan non-modal “<Nama> terpasang” dengan aksi “Sematkan”, “Kelola”, “Urungkan” (hapus). Ikon muncul di zona ekstensi hanya bila disematkan atau selama 10 detik pertama untuk menunjukkan letaknya.
5. Ekstensi yang memakai API tak didukung: sebelum pasang, dialog memberi peringatan kuning “Sebagian fitur mungkin tidak bekerja di Ompong: <daftar API>” — jangan menjanjikan kompatibilitas 100% yang belum teruji. Hasil matriks uji ekstensi menentukan daftar ini, bukan tebakan.

### 5.4 Dialog izin ekstensi

- Modal terpusat lebar 480 (maks 92vw), radius 12, latar `--surface`, tirai `rgb(11 29 31 / 0.45)`. Judul: “Tambahkan <Nama Ekstensi>?”; di bawahnya penerbit + versi + sumber (“Chrome Web Store”) dalam teks sekunder.
- Daftar izin dalam Bahasa Indonesia manusiawi, satu baris per izin dengan ikon garis + kalimat akibat, contoh: “Membaca dan mengubah data di semua situs”, “Melihat riwayat penjelajahan”, “Mengakses tab yang terbuka”. Izin berisiko tinggi (semua situs, riwayat, unduhan, clipboard) diberi penanda bentuk segitiga + label “Perlu perhatian” warna `--warning`, bukan hanya warna.
- Bila ekstensi tidak meminta izin berbahaya: satu baris tenang “Tidak meminta akses khusus.”
- Tombol: “Batal” (sekunder, kiri) dan “Tambahkan ekstensi” (utama aksen, kanan). Fokus awal pada “Batal” untuk izin berisiko tinggi, pada tombol utama untuk izin biasa. Esc = Batal. Fokus terperangkap di dialog dan kembali ke pemicu sesudahnya.
- Tautan kecil “Lihat izin teknis” membuka daftar mentah izin manifest monospace untuk pengguna mahir; tidak menggantikan daftar manusiawi.

### 5.5 Pengelola ekstensi (`ompong://extensions` atau setara)

- Kepala: judul “Ekstensi”, kolom cari, sakelar “Mode pengembang” (memunculkan “Muat ekstensi belum dikemas”, ID, dan galat), tombol “Jelajahi Chrome Web Store”.
- Daftar kartu satu kolom lebar maks 880: ikon 40, nama 15/650, versi + ukuran paket, deskripsi maks 2 baris, sakelar aktif/nonaktif di kanan, tombol “Detail”, “Izin”, “Hapus”. Ekstensi nonaktif: ikon dan nama diredupkan + label teks “Nonaktif” (bukan hanya redup).
- Detail ekstensi: izin yang diberikan (dapat dicabut per izin bila mesin mendukung), akses situs (saat diklik / situs tertentu / semua situs — pilihan radio dengan penjelasan), “Izinkan di jendela privat”, penggunaan RAM terukur ekstensi itu bila tersedia, dan tombol hapus berwarna bahaya di bagian bawah terpisah jarak.
- Keadaan kosong: glyph O kecil + “Belum ada ekstensi.” + tombol jelajahi toko. Tanpa ilustrasi stok.

### 5.6 Panel RAM & privasi

Panel samping kanan lebar 360 (dapat ditutup, tidak menggeser layout web secara permanen; di jendela sempit menjadi overlay), dibuka dari ikon perisai-garis di toolbar atau strip beranda. Dua bagian bertumpuk, angka selalu monospace dan berstempel waktu “Diukur <jam>”:

```text
RAM & Privasi                              [×]
Diukur 14.32.05 · [Ukur ulang]

RAM Ompong sekarang        412 MB
├ Antarmuka                58 MB
├ Tab aktif (3)           286 MB
└ Ekstensi (4)             68 MB
Tab tidur: 12 (tidak memakai RAM tab)
[ Tidurkan tab lain ]  [ Atur tab tidur ]

Pelacak diblokir sesi ini  37
Situs ini: 5 pelacak · cookie pihak ketiga: diblokir
[ Lihat daftar ]  [ Pengaturan privasi ]
```

- Angka adalah hasil ukur proses nyata pada saat itu; rincian per tab diurutkan terbesar, tiap baris: favicon, judul, MB, tombol “Tidurkan”/“Bangunkan”. Jangan menampilkan persen hemat atau perbandingan dengan browser lain tanpa benchmark yang dapat ditunjukkan.
- Grafik: batang horizontal sederhana satu warna aksen untuk rincian; tanpa grafik donat berwarna-warni dan tanpa animasi angka berputar.
- Daftar pelacak: domain yang diblokir + kategori (iklan/analitik/sidik jari) dalam teks; tombol “Izinkan di situs ini” per situs dengan konfirmasi dan catatan bahwa izin hanya untuk situs itu.
- Panel tidak melakukan permintaan jaringan untuk menampilkan data.

### 5.7 Pengaturan

- Tata letak dua kolom ≥900 px: rel kiri 240 (Umum, Tampilan, Tab & RAM, Privasi, Ekstensi, Unduhan, Tentang) + isi maks 760. <900 px: rel menjadi daftar atas yang dapat digulir horizontal / menu.
- Setiap pengaturan: label 14/600, penjelasan satu kalimat 13 teks sekunder, kontrol di kanan (sakelar, radio, pilihan). Perubahan berlaku seketika; tidak ada tombol Simpan global. Pengaturan berisiko (hapus data, matikan blokir pelacak) meminta konfirmasi dengan menyebut akibat persisnya.
- “Tab & RAM”: sakelar tab tidur otomatis, ambang waktu (5/15/30/60 menit), pengecualian situs, “Jangan tidurkan tab dengan audio/formulir belum terkirim” (bawaan menyala).
- “Privasi”: tingkat blokir pelacak (Standar/Ketat/Mati) dengan penjelasan akibat tiap tingkat, cookie pihak ketiga, Hapus data penjelajahan (rentang waktu + jenis data, pratinjau jumlah), izin situs.
- “Tentang”: glyph + “Ompong Browser <versi>”, tagline, tombol “Periksa pembaruan”, tautan lisensi/kode sumber. Tanpa nomor versi palsu.

## 6. Komponen dan status

Prinsip status: **bentuk + teks + warna**, tidak pernah warna saja. Semua status dapat dibaca pembaca layar sebagai teks.

### 6.1 Tab

- Tab aktif: latar `--surface`, judul `--text` 600, favicon penuh, garis bawah aksen 2 px menyatu toolbar.
- Tab latar: latar `--surface-sunken`, judul `--text-secondary`.
- **Tab tidur**: favicon diredupkan 55% + ikon bulan-garis kecil 12 px di sudut favicon + judul `--text-muted` + akhiran teks pada tooltip dan label aksesibel “(tidur)”. Klik membangunkan; memuat ulang hanya isi tab itu. Tab tidur tidak menampilkan indikator muat dan tidak berkedip.
- Tab memuat: cincin putar garis 14 px menggantikan favicon (berhenti saat selesai; hormati kurangi-gerak dengan titik berdenyut lambat atau teks “Memuat…” di label aksesibel).
- Tab bersuara: ikon speaker-garis 14 px di kanan judul + tombol bisukan pada hover/fokus; label aksesibel menyebut “sedang memutar suara”.
- Tab disematkan: lebar 40, hanya favicon, tanpa tombol tutup; judul lengkap di tooltip/label.
- Lebar tab: maks 220, min 72 sebelum bergulir; tombol tutup 20×20 target 24×24, muncul selalu pada tab aktif dan saat hover/fokus pada tab latar. Seret untuk mengurutkan; indikator sisip garis aksen 2 px.

### 6.2 Ekstensi

- Aktif: ikon penuh. Nonaktif: ikon abu/redup + label “Nonaktif” di pengelola; tidak tampil di toolbar.
- Perlu perhatian (izin baru diminta / galat): titik segitiga kecil `--warning` di sudut ikon + teks di menu ekstensi (“<Nama> meminta izin baru”), bukan lencana angka misterius.
- Lencana teks ekstensi ditampilkan apa adanya (maks 4 karakter) karena itu data ekstensi, dengan kontras teks kertas di atas petrol; lencana tidak boleh menutupi >40% ikon.

### 6.3 RAM dan privasi

- Tingkat RAM per tab (di panel): teks MB selalu tampil; penanda tambahan hanya bila >500 MB: label “Besar” + ikon segitiga `--warning`. Ambang ini label bantu, bukan vonis; jangan mewarnai hijau/kuning/merah berjenjang seperti lampu lalu lintas.
- Privasi situs: perisai-garis utuh + “Pelacak diblokir: n” bila aktif; perisai tercoret + “Blokir mati di situs ini” bila pengguna mengizinkan; gembok tercoret + “Tidak aman” untuk HTTP. Ketiganya berbeda bentuk dan teks.
- Sakelar: trek 40×24, kenop 18; menyala = trek `--accent`, kenop kertas, tanda centang kecil di kenop/trek; mati = trek `--border-strong`, kenop `--surface-raised`. Label teks selalu di samping; keadaan terbaca tanpa warna.
- Tombol utama: latar `--accent`, teks `--on-accent`, tinggi 40 desktop/48 mobile, radius 10 (pil hanya di beranda/dialog utama). Tombol sekunder: latar transparan, garis `--border-strong`, teks `--text`. Tombol bahaya: teks/garis `--danger`, latar penuh bahaya hanya pada konfirmasi terakhir.
- Kolom isian: tinggi 40/48, latar `--surface-raised`, garis `--border-strong`, fokus garis aksen 2 px; label selalu terlihat di atas/di samping, bukan hanya placeholder; galat di bawah kolom dengan ikon segitiga + kalimat perbaikan.
- Pemberitahuan (*toast*): bawah tengah desktop / bawah mobile, latar petrol `#0C2B2E` teks kertas (kedua tema), maks satu baris + satu aksi, hilang 6 detik, dapat ditutup, tidak menutupi toolbar/dialog.

## 7. Layout mobile (Android/iOS, <600 px)

Prinsip: satu tangan, target sentuh ≥44×44 (Android 48 dp), alamat dan navigasi di bawah (jangkauan jempol), isi web maksimal.

```text
┌──────────────────────────────┐
│  area web                    │
│                              │
├──────────────────────────────┤
│ [perisai] alamat…    [tab 3] │ 56  bilah alamat bawah
│ ‹    ›    [+]    [ekstensi] ⋯│ 52  bilah alat bawah
└──────────────────────────────┘
```

- Bilah alamat bawah: ikon privasi/keamanan kiri (target 44), domain di tengah, penghitung tab (kotak membulat berisi angka; tab tidur ditandai titik kecil + teks di pengalih tab), menu `⋯`. Mengetuk alamat membuka layar cari/alamat penuh dengan saran dan papan ketik; Esc/tombol kembali membatalkan tanpa mengubah URL.
- Bilah alat: Kembali, Maju, Tab baru, Ekstensi, Menu. Ekstensi di mobile: lembar bawah (*bottom sheet*) berisi daftar ekstensi terpasang (ikon + nama + status), “Kelola ekstensi”, “Jelajahi Chrome Web Store”. Batas platform dinyatakan jujur di lembar itu bila ekstensi tertentu tidak dapat berjalan di mobile — jangan tampilkan tombol yang diam-diam tidak bekerja.
- Pengalih tab: kisi 2 kolom kartu pratinjau; tab tidur berlabel pita “Tidur” + ikon bulan dan pratinjau diredupkan; geser untuk tutup, tombol tutup 44. Jumlah tab aktif vs tidur ditulis di kepala (“3 aktif · 12 tidur”).
- Beranda mobile: glyph 72, kata 24, tagline 14 (boleh dua baris rata tengah), kolom cari 52, pintasan kisi 4 kolom, strip status bertumpuk. Tanpa gulir horizontal.
- Dialog izin mobile: lembar bawah penuh lebar, daftar izin sama seperti desktop, tombol Batal/Tambahkan bertumpuk (utama di atas, tinggi 52), tidak ada tombol kecil di sudut.
- Panel RAM & privasi mobile: layar penuh dari menu, angka dan daftar sama seperti desktop, tombol “Tidurkan tab lain” tetap 48 tinggi.
- Pengaturan mobile: daftar satu kolom, baris ≥56 tinggi, sakelar kanan; kembali dengan gestur/tombol sistem.
- Zona aman: hormati takik dan bilah gestur; bilah bawah tidak menutupi konten web (area web menyusut, bukan tertimpa), kecuali mode layar penuh video.
- Tablet 600–900 px: pakai layout desktop ramping (toolbar atas) dengan target 44; jangan memaksakan bilah bawah ponsel.

## 8. Aksesibilitas (WCAG 2.2 AA sebagai lantai)

- Kontras sesuai §2.3; fokus terlihat selalu: cincin 2 px `--focus-ring` offset 2 px, tidak pernah `outline: none` tanpa pengganti setara.
- Semua tombol ikon punya label aksesibel Bahasa Indonesia (“Kembali”, “Muat ulang”, “Ekstensi: <nama>”, “Panel RAM dan privasi”) dan tooltip visual yang sama.
- Urutan Tab logis: tab strip → toolbar → kolom alamat → ekstensi → menu → isi web. Pintasan papan ketik standar browser dipertahankan (Ctrl/Cmd+T/W/L/R, Ctrl+Tab, Ctrl+Shift+T) dan dicantumkan di menu; pintasan baru tidak menimpa pintasan sistem/situs.
- Target: desktop ≥24×24 (usahakan 32), mobile ≥44×44 (Android 48 dp), jarak antar target ≥8.
- Status (tidur, nonaktif, diblokir, besar, tidak aman) selalu bentuk+teks, §6; pembaca layar mengumumkan perubahan penting (tab terbangun, ekstensi terpasang, izin ditolak) lewat live-region sopan, tanpa mengumumkan tiap pelacak yang diblokir.
- Skala teks 200% dan zoom UI 200%: tidak ada teks izin/label yang terpotong hilang; dialog dapat digulir; toolbar membungkus, bukan menyembunyikan tombol keamanan.
- Mode kontras paksa (Windows Forced Colors / `forced-colors: active`): logo monokrom memakai `currentColor`, garis dan fokus memakai warna sistem (`ButtonText`, `Highlight`); jangan melawan dengan `forced-color-adjust: none` pada kontrol.
- Kurangi gerak dan kurangi transparansi dihormati; tidak ada konten berkedip >3×/detik; indikator muat berhenti saat selesai/galat.
- Bahasa UI: Bahasa Indonesia baku yang ringkas; istilah teknis (RAM, cookie, ekstensi) dipertahankan dan dijelaskan saat pertama muncul di pengaturan. Angka memakai pemisah ribuan Indonesia (1.024 MB) dan satuan konsisten (MB/GB).

## 9. Kriteria audit visual logo 16–512 px

Auditor memeriksa raster nyata (bukan hanya SVG diperbesar) pada latar terang `#F4F1E8`, putih, gelap `#0B1D1F`, dan transparan di atas papan catur. Ukuran wajib: **16, 20, 24, 32, 48, 64, 128, 256, 512**.

| Ukuran | Lulus bila |
|---|---|
| 16 | Varian kecil dipakai; celah terlihat sebagai celah (≥1,75 px, target 2,0), stroke ≥2,25 px, lubang tengah terbuka ≥6,5 px, tidak ada jembatan piksel menutup celah, siluet terbaca O bukan C/gembok/mata |
| 20–24 | Varian kecil; celah dan segmen enamel dapat dibedakan dari cincin utama tanpa memperbesar |
| 32 | Master; celah tegas di kanan atas, muka potong sejajar, segmen enamel tidak menyatu dengan celah (jembatan petrol terlihat) |
| 48–64 | Proporsi §1.2 terukur dari raster (stroke/diameter 0,20±0,01); tidak ada tepi bergerigi kasar pada lengkung |
| 128–256 | Tidak ada artefak mask (garis rambut, sisa potongan), ujung segmen enamel rata, warna persis hex token |
| 512 | Geometri sama dengan angka §1.2 sampai ±1 unit; ubin (bila ada) radius 112 dan glyph di dalam zona aman 80% |

Pemeriksaan tambahan yang wajib gagalkan aset bila dilanggar:

1. Monokrom hitam-putih dan putih-hitam tetap terbaca pada 16 dan 32 px.
2. Di atas latar gelap memakai versi gelap (§1.4), bukan hasil invert/filter.
3. Clearspace 1x dan ukuran minimum dipatuhi di semua penempatan (README, situs, tentang, toko aplikasi).
4. Tidak ada unsur terlarang: api/gunung/lava/oranye, gradien ungu–biru, kaca, emoji, gigi/mulut, titik tengah.
5. Berdampingan dengan ikon browser lain pada ukuran sama, Ompong dapat dibedakan hanya dari celah + palet petrol/teal/kertas, tanpa membaca namanya.
6. Nama berkas dan metadata tidak mengklaim ukuran yang tidak ada; setiap ukuran ekspor benar-benar diraster dari master/varian yang benar (16–24 dari varian kecil, ≥32 dari master).

Audit UI pendamping (sebelum rilis): tangkapan layar terang+gelap untuk beranda, toolbar+ekstensi, bilah CWS, dialog izin berisiko dan biasa, pengelola ekstensi, panel RAM/privasi, pengaturan, serta mobile bilah bawah/pengalih tab/lembar izin; periksa kontras §2.3, fokus papan ketik terlihat di tiap layar, target sentuh mobile, dan tidak ada angka RAM/pelacak contoh yang tampil sebagai data nyata.

## 10. Ringkasan keputusan untuk pelaksana

1. Satu glyph, satu celah: master 512 (diameter 352, stroke 72, celah 56 di −45°) dan varian kecil 16–24 px (diameter 384, stroke 80, celah 64).
2. Palet kertas/petrol/teal terkunci; token terang-gelap dan kontras di §2 adalah kontrak, bukan saran.
3. Font native sistem di semua OS; ikon garis SVG lokal; tanpa emoji, gradien, kaca, atau aset unduhan untuk chrome UI.
4. Ekstensi CWS dipasang lewat bilah + dialog izin manusiawi; batas kompatibilitas dinyatakan sebelum pasang.
5. RAM/privasi selalu angka terukur berstempel waktu; belum diukur ditulis “Belum diukur”.
6. Status selalu bentuk+teks+warna; aksesibilitas AA adalah syarat lulus, bukan tahap akhir.

## 11. Koreksi geometri setelah audit visual

Render pertama dengan celah 56 unit dan segmen teal −18° s.d. +18° terbaca
sebagai huruf **C**, bukan O, pada ukuran besar. Geometri final yang dipakai
aset di `assets/brand/` (dihasilkan `tools/generate_brand.py`): celah diagonal
**34 unit** di −45°, segmen teal **−40° s.d. −14°** tepat di bawah celah;
varian kecil celah 40 unit. Hasilnya terbaca O bercelah pada 512 px dan tetap
terbaca pada 16 px (diperiksa visual pada brand sheet).
