# Ompong iOS — README uji

## Status jujur

Fondasi sumber SwiftUI/WKWebView di `OmpongApp/` + target Safari Web
Extension subset. **Runtime BELUM terbukti**: VM kerja Linux tanpa
Mac/Xcode/Swift — belum ada kompilasi, simulator, perangkat, TestFlight,
atau App Store. Jangan klaim sebaliknya.

Mesin wajib WKWebView di iOS. Ekstensi Chrome tidak berjalan apa adanya;
yang disediakan subset Safari Web Extension + Shield `WKContentRuleList`,
batasnya dinyatakan terang-terangan. Tidak ada klaim "100% ekstensi jalan".

## Yang ada di kode

- Tata letak mobile arah mockup v2-mobile: halaman penuh, bilah bawah
  (mundur/maju, alamat membulat, Shield, hitungan tab, menu), tema gelap.
- Tab banyak (grid tab), tab privat non-persisten tanpa riwayat,
  `target=_blank` jadi tab baru, bagikan (ShareLink).
- Bookmark, riwayat, pengaturan (JSON di Documents), unduhan ke
  Documents dan terlihat di app Files (`WKDownloadDelegate`).
- **Ompong Shield**: `WKContentRuleList` 264 aturan dari daftar bawaan
  yang sama dengan macOS (konverter di `platform/apple-shared/`; 2
  scriptlet dilewati dan dilaporkan). Panel per situs: aktif/mati per
  host, HTTPS, blokir JavaScript. Tanpa penghitung blokir karangan —
  WebKit tidak menyediakannya.
- **Safari Web Extension subset** (`OmpongApp/SafariExtension/`):
  `manifest.json` (content script kosmetik YouTube/Spotify, popup,
  background non-persisten, izin `activeTab`+`storage`) +
  `SafariWebExtensionHandler` untuk pesan native. Ini membuktikan jalur
  Safari, bukan mesin ekstensi Chrome; pemblokiran jaringan tetap
  `WKContentRuleList` di app utama.
- Struktur proyek: `OmpongApp/project.yml` (XcodeGen) dengan target app +
  ekstensi ter-embed, `Info.plist`, entitlements, ikon 1024.
  Entitlement `com.apple.developer.web-browser` (browser bawaan) butuh
  persetujuan Apple — dinyatakan di berkas, **belum** diberikan.

## Uji yang sudah jalan (Linux)

```sh
python3 platform/apple-shared/ShieldRules/test_shield_to_content_rules.py
python3 platform/apple-shared/check_apple_foundation.py
```

Membuktikan: konverter Shield, plist/JSON valid, referensi manifest
Safari ada (popup/background/content/locale), aturan bundel cocok,
kurung Swift seimbang.

## Uji wajib di Mac (belum terbukti)

1. `brew install xcodegen && cd platform/ios/OmpongApp && xcodegen generate`
   lalu buka `Ompong.xcodeproj` di Xcode; atur tim penandatanganan.
2. Build + jalan di simulator/perangkat: tab, privat, bookmark, riwayat,
   unduhan ke Files, panel Shield per situs.
3. Aktifkan ekstensi di Pengaturan Safari, cek popup + kosmetik
   YouTube/Spotify; catat hasil matriks uji nyata Shield.
4. Ukur memori tab banyak (batas iOS), ajukan entitlement browser bawaan
   ke Apple bila mau jadi browser default.
