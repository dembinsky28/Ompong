# Ompong macOS — README uji

## Status jujur

Fondasi sumber Swift/WKWebView di `OmpongApp/` + struktur `.app` di
`dist/Ompong-0.1.0-macos-placeholder.zip` (nama placeholder disengaja,
audit M-1). **Runtime BELUM terbukti**: VM kerja Linux tanpa
Mac/Xcode/Swift (toolchain Swift diperiksa dan tidak tersedia), jadi kode
belum dikompilasi, belum ada aplikasi yang jalan, dan executable di dalam
zip adalah **placeholder berlabel, bukan biner**. Kompilasi dan uji jalan
wajib Mac + Xcode. Jangan klaim sebaliknya.

Jalur ekstensi Chrome penuh tetap CEF (lihat `README.md` di folder ini);
shell WKWebView ini membuktikan UI/Shield/subset ekstensi konten lebih dulu.

## Yang ada di kode

- Jendela gelap arah Madify: strip tab, bilah alamat membulat, bintang
  bookmark, ikon Shield, unduhan, ekstensi, menu.
- Tab banyak + tab privat (`WKWebsiteDataStore.nonPersistent`, tidak
  dicatat ke riwayat), pulihkan sesi, target `_blank` jadi tab baru.
- Navigasi: alamat/pencarian, mundur/maju/muat ulang, progres, zoom,
  cari di halaman, naikkan HTTP→HTTPS (kecuali localhost).
- Bookmark, riwayat (maks 2.000), pengaturan, unduhan ke folder Unduhan
  (`WKDownloadDelegate`), semua tersimpan JSON di Application Support.
- **Ompong Shield**: `WKContentRuleList` hasil konversi daftar bawaan
  (`platform/apple-shared/ShieldRules/`, 264 aturan; 2 scriptlet dilewati
  dan dilaporkan karena WebKit tidak menjalankannya). Panel per situs:
  aktif/mati per host, HTTPS, blokir JavaScript. WebKit tidak memberi
  penghitung blokir per tab — panel menampilkan jumlah aturan, bukan
  angka blokir karangan.
- **Ekstensi subset jujur**: folder unpacked `manifest.json` →
  content script js/css disuntik `WKUserScript` dengan penjaga hostname;
  izin/background di luar subset dilaporkan. CRX/Chrome Web Store dan
  `chrome.*` penuh **tidak** jalan di WKWebView — itu jalur CEF.

## Uji yang sudah jalan (Linux)

```sh
python3 platform/apple-shared/ShieldRules/test_shield_to_content_rules.py
python3 platform/apple-shared/check_apple_foundation.py
```

Membuktikan: parser konverter (termasuk regex url-filter cocok/tidak cocok
untuk domain & path), plist/JSON/YAML valid dan konsisten (bundle id,
versi, deployment target), semua path `project.yml` macOS+iOS ada, aturan
bundel sama dengan hasil konversi, kurung/impor/tipe Swift, sintaks JS
ekstensi (node), struktur zip placeholder dan isinya sama persis sumber,
label jujur README. Checker mencetak SKIP untuk `swiftc -parse` karena
toolchain Swift tidak ada di VM — SKIP itu bukan bukti sintaks/kompilasi.

## Uji wajib di Mac (belum terbukti)

1. Di Mac, salah satu: `cd platform/macos/OmpongApp && ./build-app.sh`
   (SwiftPM) atau `xcodegen generate` lalu buka `Ompong.xcodeproj` di
   Xcode (isi DEVELOPMENT_TEAM). Kompilasi Swift, bundel `.app`, tanda
   tangan. Perbaiki galat kompilasi bila ada; kode belum pernah
   dikompilasi.
2. Buka `build/Ompong.app`: tab, alamat, bookmark, riwayat, unduhan,
   tab privat (cek tidak masuk riwayat), pulihkan sesi.
3. Shield: buka situs beriklan + YouTube/Spotify, bandingkan Shield
   aktif/mati per situs; catat matriks uji nyata (iklan first-party yang
   menyatu stream tidak dijanjikan hilang).
4. Ekstensi: muat folder unpacked contoh (`prototype/extension-example`),
   cek content script di tab baru dan laporan izin tak didukung.
5. Ukur RAM idle/10 tab dan ukuran `.app`; notarization butuh akun
   Apple Developer (belum dilakukan).
