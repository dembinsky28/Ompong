# Benchmark Ompong

Tidak ada klaim performa yang diterbitkan tanpa data mentah di
`benchmarks/results/`. Dokumen ini mencatat benchmark yang **sudah dijalankan**
beserta batasnya, lalu rencana perbandingan yang belum dijalankan.

## Sudah dijalankan: Ompong Linux vs Chromium polos headless (2026-12-23)

Harness: `node benchmarks/run.mjs --reps 5`
Data mentah: `results/benchmark-2026-12-23.json` + `.csv`,
ringkasan: `results/benchmark-2026-12-23-summary.md`.

Kenapa lawannya Chromium polos, bukan Madify/Brave/Edge: Madify adalah
aplikasi Windows dan tidak bisa jalan di VM Linux ini, jadi **tidak ada data
vs Madify** dan tidak boleh ada klaim melawan Madify dari benchmark ini.
Brave/Edge juga tidak terpasang di VM. Ompong Linux adalah shell Rust yang
menjalankan mesin Chromium sistem lewat CDP, jadi perbandingan yang jujur di
mesin ini adalah shell Ompong + mesinnya melawan mesin yang persis sama
(chrome-headless-shell Google Chrome for Testing 160.0.8195.19, yang memang
ditemukan dan dipakai Ompong) tanpa shell. Selisihnya adalah biaya
shell + Shield + API lokal Ompong di atas mesin yang sama. Chromium polos
headless-shell bukan Brave/Edge/Chrome desktop: tanpa UI browser, ekstensi,
atau layanan akun.

Metode ringkas: profil segar tiap run, urutan A/B bergantian, 5 pengulangan,
fixture lokal yang sama (HTML 38.928 B + CSS/JS/6 SVG/JSON, `no-store`),
start sampai siap, idle (beranda Ompong vs `about:blank` Chromium — konten
idle tidak identik), lalu 1/5/10 tab fixture dibuka berurutan. RAM adalah
jumlah RSS dan PSS (smaps_rollup) seluruh pohon proses dari `/proc` setelah
settle 2,5 detik; PSS angka utama. Flag Chromium meniru flag mesin Ompong.
Definisi persis start/muat ada di field `method` JSON hasil.

Median (rentang min–maks):

| Metrik | Ompong Linux | Chromium polos |
|---|---|---|
| Start sampai siap | 2316 ms (1887–2501) | 871 ms (437–1595) |
| Idle PSS | 165,9 MB (135,7–169) | 154,7 MB (152,4–155,4) |
| 1 tab fixture PSS | 215,7 MB (182–219,9) | 183 MB (177,5–185,4) |
| 5 tab fixture PSS | 324,5 MB (283,3–327) | 256,3 MB (249,9–258,8) |
| 10 tab fixture PSS | 461,5 MB (409,3–463,5) | 347,2 MB (333,9–349,1) |
| Kenaikan PSS idle → 10 tab | 295,6 MB | 192,5 MB |
| CPU pohon proses s.d. 10 tab | 3,9 dtk (3,68–4,54) | 1,6 dtk (1,52–1,69) |
| Muat fixture per tab | 1297,5 ms (913–2723, n=50) | 407,5 ms (218–699, n=50) |
| Proses pada 10 tab | 17 | 15 |

Disk: biner shell Ompong 904.224 B; paket dist Linux tar.gz 466.130 B
**tanpa mesin** — Ompong Linux memakai Chromium sistem. Biner mesin
226.336.080 B, folder mesin 303.480.141 B. Jadi disk marginal Ompong kecil
bila Chromium/Chrome sudah terpasang, tetapi instalasi mandiri
shell + mesin lebih besar dari mesin saja.

### Bacaan jujur hasil ini

Di atas mesin yang sama, Ompong Linux saat ini **lebih berat dan lebih
lambat** dari Chromium polos di semua metrik yang diukur: idle +11 MB PSS,
10 tab +114 MB PSS (+33%), kenaikan RAM per tab lebih besar, muat halaman
fixture ±3,2× lebih lambat, CPU ±2,4×. Itu biaya arsitektur shell saat ini,
bukan keunggulan ringan. Tersangka overhead yang terlihat di kode: screencast
tab aktif selalu berjalan (`Page.startScreencast` JPEG q72,
`everyNthFrame=1`) walau tidak ada klien UI terhubung, intersepsi Fetch
Shield per permintaan, dan evaluate/bootstrap per tab. Benchmark ini tidak
mengisolasi kontribusi masing-masing; itu pekerjaan optimasi berikutnya,
bukan alasan mengabaikan angkanya.

Batas pengukuran:

- UI shell Ompong tidak dirender jendela host (tanpa `--open`), jadi biaya
  render UI di jendela/browser host tidak terhitung: RAM Ompong terukur
  adalah batas bawah pemakaian nyata.
- Shield Ompong aktif (default); Chromium polos tanpa pemblokir. Selisih
  muat mencakup biaya fitur itu.
- Tidak ada tab-sleep/discard di kedua sisi; 10 tab semuanya hidup.
  Fixture ringan-sedang buatan sendiri, bukan snapshot situs nyata.
- Host VM bersama dan terbebani proses lain (load average 0,65–16,96
  selama run); waktu start/muat berderau besar, PSS jauh lebih stabil.
  Jangan kutip median tanpa rentang.
- Biner `target/release/ompong` berubah di tengah run oleh kerja paralel
  lain (900.528 B → 904.224 B); rep awal/akhir mungkin build sedikit
  berbeda. Dicatat juga di field `caveatsAddedAfterRun` JSON hasil.

## Sudah dijalankan: Shield situs nyata (2026-12-23)

`node tests/shield-real.mjs --settle 20000 --out benchmarks/results/shield-real-2026-12-23.json <url...>`
Ringkasan: `results/shield-real-2026-12-23.md`; data mentah JSON di folder
yang sama. Tanpa login, scroll bertahap 20 detik, keputusan dari Rust core.

| Situs | Permintaan | Diblokir |
|---|---:|---:|
| youtube.com | 140 | 2 (DoubleClick) |
| open.spotify.com | 115 | 1 (Sentry tracker; iklan tidak teramati tanpa login/pemutaran) |
| kompas.com | 320 | 34 |
| detik.com | 223 | 12 (4 URL unik) |
| tribunnews.com | 14 | 1 — halaman "Akses ditolak" (bot), bukan beranda normal |

Iklan first-party/SSAI di dalam stream YouTube/Spotify tidak dibuktikan
hilang oleh uji ini; lihat batas lengkap di ringkasan Shield.

## Rencana yang belum dijalankan: vs Madify, Edge, Brave, Firefox

Perbandingan melawan browser utuh hanya sah di OS dan mesin yang sama
(Madify/Edge/Brave di Windows), belum dieksekusi, dan tidak ada klaim
sebelum data mentahnya masuk `benchmarks/results/`.

Aturan perbandingan yang adil:

- Mesin dan build OS sama, profil segar, tanpa ekstensi dulu; skenario
  ekstensi identik diukur terpisah.
- Situs snapshot lokal (tanpa iklan live/A-B test) untuk muat berulang.
- Skenario: cold start, warm start, idle home, 1/10/50/100/500 tab,
  session restore, idle 10 menit, bangunkan tab tidur, suite lag jaringan.
- Dua rezim: default pabrik, dan agresivitas tab-sleep disetarakan.
- Metrik: Private Working Set/PSS pohon proses, commit, CPU, jumlah
  proses, ukuran profil disk, waktu muat.
- Minimal 5 pengulangan; laporkan median dan rentang, bukan run tercepat.
- Terbitkan versi browser, daftar situs, skrip, dan data mentah.

## Harness

- `run.mjs` — benchmark Ompong Linux vs Chromium polos di atas.
- `harness.py` — helper lama: RSS/CPU pohon proses satu PID di Linux
  (`/proc`), cetak JSON.
- Pengukuran Windows memakai definisi skenario yang sama dengan
  Performance Counters/ETW; angka hanya sebanding dalam satu OS dan mesin.
