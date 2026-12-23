# Hasil benchmark 2026-12-23 — Ompong Linux vs Chromium polos headless (mesin sama)

Dihasilkan `node benchmarks/run.mjs --reps 5`. Data mentah: `benchmark-2026-12-23.json` + `.csv` di folder ini.
Median (rentang min–maks). PSS = RAM pohon proses, halaman bersama tidak dihitung ganda.

| Metrik | Ompong Linux | Chromium polos |
|---|---|---|
| Start sampai siap | 2316 ms (1887–2501, n=5) | 871 ms (437–1595, n=5) |
| Idle PSS (beranda vs about:blank) | 165.9 MB (135.7–169, n=5) | 154.7 MB (152.4–155.4, n=5) |
| Idle RSS | 457.6 MB (452.3–459.1, n=5) | 371.2 MB (367.7–372.8, n=5) |
| 1 tab fixture PSS | 215.7 MB (182–219.9, n=5) | 183 MB (177.5–185.4, n=5) |
| 5 tab fixture PSS | 324.5 MB (283.3–327, n=5) | 256.3 MB (249.9–258.8, n=5) |
| 10 tab fixture PSS | 461.5 MB (409.3–463.5, n=5) | 347.2 MB (333.9–349.1, n=5) |
| 10 tab fixture RSS | 1660.9 MB (1607.5–1666.6, n=5) | 1450.5 MB (1411.1–1469.8, n=5) |
| Proses pada 10 tab | 17 (17–17, n=5) | 15 (15–15, n=5) |
| CPU pohon proses total s.d. 10 tab | 3.9 dtk (3.68–4.54, n=5) | 1.6 dtk (1.52–1.69, n=5) |
| Muat halaman fixture per tab | 1297.5 ms (913–2723, n=50) | 407.5 ms (218–699, n=50) |
| Ukuran profil setelah run | 1258377 B (1258353–1258377, n=5) | 1256172 B (1256172–1256172, n=5) |
| Kenaikan PSS idle → 10 tab (dari median) | 295.6 MB | 192.5 MB |

Disk: biner shell Ompong 904224 B; biner mesin 226336080 B; folder mesin 303480141 B; paket dist Linux tar.gz 466130 B (tanpa mesin — mesin memakai Chromium sistem).

Batas: lihat field `limits` di JSON dan README benchmarks. Madify tidak diukur (Windows, tidak bisa di VM ini); Chromium polos bukan Brave/Edge; UI shell Ompong tidak dirender jendela host sehingga RAM Ompong adalah batas bawah.
