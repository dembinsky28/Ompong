# Ompong Browser — Rancangan Teknis Core + Ekstensi

Status: rancangan untuk diimplementasikan pelaksana, mulai dari Linux.
Seluruh kode ditulis orisinal. Dokumen ini tidak menyalin, meng-clone,
membangun, atau menjalankan kode Madify/pihak ketiga mana pun; Madify
hanya disebut sebagai referensi rasa/tampilan yang diminta Bos.


## 1. Keputusan arah dan batas jujur platform

Target Bos: tampilan/rasa seperti Madify, lebih ringan dan kencang,
tab sangat banyak dengan RAM/disk sangat kecil, ekstensi Chrome Web
Store (CWS) dipasang langsung dan dikelola di Ompong, tanpa VPN
bawaan, tersedia Windows/Linux/macOS/Android/iOS, keamanan/privasi/
data tingkat tinggi, dan semua klaim terukur lewat benchmark +
matriks uji ekstensi.

Konflik teknis yang harus dinyatakan apa adanya, bukan ditutupi:

| Jalur engine | Kelebihan | Kekurangan | Ekstensi CWS |
|---|---|---|---|
| CEF / fork Chromium (desktop) | Kompatibilitas web + ekstensi terbaik, proses renderer terisolasi, API `chrome.*` bisa diimplementasikan paling lengkap | Disk besar (ratusan MB), RAM per renderer mirip Chromium; "paling ringan" hanya bisa menang lewat governor tab, bukan engine | Paling lengkap (target utama desktop) |
| Engine adapter terpilih: WebView2 (Windows), CEF Chrome-style (Linux/macOS), Chromium/GeckoView (Android, spike), WKWebView + konverter Safari (iOS) | Ekstensi diprioritaskan di tiap OS; Windows tetap tipis karena runtime milik OS | Linux/macOS/Android membundel mesin: disk/RAM lebih besar, update keamanan tanggung jawab Ompong; iOS hanya subset konversi | Desktop: target CWS langsung; Android: target WebExtensions/ala Chrome; iOS: subset saja, bukan 100% |
| iOS (WKWebView, aturan Apple) | Satu-satunya jalur yang diizinkan App Store | Wajib WebKit; tidak ada ekstensi Chrome; JIT/ekstensi native dibatasi | Tidak ada. Hanya fitur bawaan Ompong (blokir konten via WKContentRuleList, reader, dsb.) |
| Android WebView | Ringan, bawaan OS | Tidak mendukung ekstensi Chrome sama sekali | Tidak ada. Hanya modul bawaan/userscript terbatas bila Bos menyetujui |

Konsekuensi desain:

1. **Core tidak boleh bergantung pada engine.** Semua logika yang bisa
   dites tanpa OS/engine (governor tab, verifikasi CRX, parsing
   manifest, izin, match pattern, DNR, kebijakan privasi/jaringan,
   router pesan ekstensi) hidup di crate core murni.
2. **Shell per platform tipis.** Shell hanya: jendela, engine web,
   input, penyimpanan berkas, keychain, notifikasi OS, pengukuran RAM.
3. **Kemampuan ekstensi dinyatakan per shell lewat matriks kapabilitas**
   (§6.9), ditampilkan jujur di UI ("ekstensi ini butuh API X yang
   belum tersedia di platform ini"), bukan gagal diam-diam.
4. Adapter sudah ditetapkan demi ekstensi: WebView2 (Windows), CEF
   Chrome-style (Linux/macOS), Chromium/GeckoView (Android, diputuskan
   spike), WKWebView + konverter subset Safari (iOS). Yang masih gerbang
   benchmark/spike adalah apakah tiap adapter lulus anggaran disk/RAM,
   matriks ekstensi, dan kecepatan tambalan — bukan lagi memilih webview
   sistem yang mengorbankan ekstensi.

Target terukur (target, bukan hasil; wajib dibuktikan benchmark):

| Metrik | Target awal | Cara ukur |
|---|---|---|
| RAM idle, 1 tab kosong | sekecil mungkin; catat angka per shell | RSS/PSS proses tree setelah 60 dtk idle |
| RAM 100 tab (95 discarded) | mendekati RAM 5 tab aktif + metadata | skenario tab campuran tetap, PSS |
| Metadata per tab discarded | ≤ 4 KiB di RAM (di luar favicon cache disk) | uji unit ukuran struktur + profil heap |
| Cold start ke tab pertama interaktif | catat; bandingkan Madify/Chrome di mesin sama | 10x run, median |
| Ganti tab aktif (sudah warm) | < 100 ms ke frame pertama | timestamp input→present |
| Disk instalasi | catat per shell; jalur WebView sistem target < 50 MB di luar engine OS | ukuran paket |
| Pasang ekstensi CWS umum | < 5 dtk di luar unduhan | dari klik sampai popup bisa dibuka |

## 2. Struktur workspace Rust modular

```text
ompong/
├─ Cargo.toml                  # workspace, pin versi, profil release
├─ crates/
│  ├─ ompong-core/             # MURNI: tanpa OS, tanpa fs/net/thread/jam
│  │  ├─ src/lib.rs            # #![forbid(unsafe_code)]
│  │  ├─ ids.rs                # TabId, ProfileId, ExtensionId, FrameId
│  │  ├─ tabs/                 # model tab, state machine, governor (§3)
│  │  ├─ session.rs            # serialisasi sesi/tab discarded
│  │  ├─ url.rs                # normalisasi URL, skema yang diizinkan
│  │  ├─ policy/               # kebijakan privasi/jaringan (§7)
│  │  └─ clock.rs              # trait Clock (waktu diinjeksi)
│  ├─ ompong-ext/              # MURNI: format & logika ekstensi
│  │  ├─ crx.rs                # parse + verifikasi CRX3 (§6.2)
│  │  ├─ zip_guard.rs          # validasi arsip sebelum ekstrak (§6.3)
│  │  ├─ manifest.rs           # MV2/MV3 (§6.4)
│  │  ├─ permissions.rs        # katalog izin + diff update (§6.5, §6.8)
│  │  ├─ match_pattern.rs      # grammar match pattern Chrome
│  │  ├─ content_scripts.rs    # pencocokan injeksi
│  │  ├─ dnr.rs                # declarativeNetRequest matcher (§6.5)
│  │  ├─ router.rs             # router pesan chrome.* + cek izin
│  │  └─ registry.rs           # state instal per profil/privat (§6.8)
│  ├─ ompong-storage/          # trait penyimpanan; impl per shell
│  ├─ ompong-engine/           # trait WebEngine + kapabilitas (§2.2)
│  ├─ ompong-ui-state/         # state UI murni: tab strip virtual,
│  │                           # toolbar, pin ekstensi, omnibox ranking
│  └─ ompong-testkit/          # fixture builder: CRX/manifest/tab palsu
├─ shells/
│  ├─ linux/                   # shell native + CEF Chrome-style
│  ├─ windows/                 # Win32 + WebView2
│  ├─ macos/                   # AppKit/SwiftUI tipis + CEF Chrome-style
│  ├─ android/                 # Kotlin tipis + Chromium/GeckoView (spike); core via JNI/UniFFI
│  └─ ios/                     # Swift tipis + WKWebView + konverter Safari; core via FFI
└─ tools/
   ├─ bench/                   # skenario RAM/startup/tab, output JSON
   └─ ext-matrix/              # harness uji 50 kategori ekstensi (§9)
```

### 2.1 Aturan core murni

- `ompong-core` dan `ompong-ext`: `#![forbid(unsafe_code)]`, tanpa
  `std::fs`, `std::net`, `std::thread`, jam sistem, RNG sistem, atau
  variabel lingkungan. Waktu, byte acak, kriptografi, dan I/O masuk
  lewat trait yang diinjeksi shell:

```rust
pub trait Clock { fn now_ms(&self) -> u64; }              // monotonik
pub trait Entropy { fn fill(&self, buf: &mut [u8]); }
pub trait SignatureVerifier {                              // RSA/ECDSA
    fn verify_sha256(&self, spki_der: &[u8], sig: &[u8],
                     signed: &[u8]) -> Result<KeyKind, VerifyError>;
    fn sha256(&self, data: &[u8]) -> [u8; 32];
}
pub trait BlobStore {                                      // per profil
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError>;
    fn put_atomic(&self, key: &str, val: &[u8]) -> Result<(), StoreError>;
    fn delete(&self, key: &str) -> Result<(), StoreError>;
}
```

- Semua keputusan core adalah fungsi murni: `input snapshot -> output
  aksi`. Shell yang mengeksekusi aksi ke engine/OS. Ini membuat
  governor, kebijakan jaringan, dan router ekstensi bisa diuji unit
  deterministik tanpa membuka browser.
- Serialisasi state memakai format berversi (`schema_version`) agar
  upgrade/downgrade aplikasi tidak merusak profil; migrasi adalah
  fungsi murni yang dites dengan fixture versi lama.
- Error bertipe (`enum`), bukan string bebas, agar UI bisa menampilkan
  pesan Bahasa Indonesia yang tepat dan tes bisa mencocokkan varian.

### 2.2 Trait engine dan kapabilitas

```rust
pub struct EngineCaps {
    pub extensions: ExtSupport,        // Full | Shim | None
    pub process_per_tab: bool,
    pub freeze_page: bool,             // Page Lifecycle freeze
    pub discard_tab: bool,             // buang renderer, simpan state
    pub request_intercept: Intercept,  // Full | ObserveOnly | None
    pub content_script_worlds: bool,   // isolated world
    pub service_worker_ext: bool,
    pub pdf_viewer: bool,
    pub devtools: bool,
}
pub trait WebEngine {
    fn caps(&self) -> EngineCaps;
    fn create_view(&mut self, tab: TabId, profile: ProfileId)
        -> Result<ViewHandle, EngineError>;
    fn load(&mut self, view: ViewHandle, url: &Url);
    fn freeze(&mut self, view: ViewHandle);
    fn discard(&mut self, view: ViewHandle);   // renderer dibuang
    fn measure_ram(&self, view: ViewHandle) -> Option<u64>; // byte PSS
}
```

Shell yang tidak mampu melakukan sesuatu menyatakan `false`; core
menyesuaikan strategi (mis. tanpa `freeze_page`, governor langsung
melompat Warm → Discarded) dan UI tidak menjanjikan fitur itu.


## 3. Model tab governor dan anggaran RAM

Tujuan: tab sangat banyak terasa ringan karena yang mahal (renderer)
hanya hidup untuk sedikit tab; sisanya metadata kecil + state sesi di
disk. Ini satu-satunya cara jujur menang RAM melawan browser berbasis
Chromium pada jumlah tab besar.

### 3.1 State machine tab

```text
            buka/restore            load selesai
  (baru) ─────────────► Loading ─────────────► Active
                           │                     │  ▲
                           │ gagal               │  │ dipilih user
                           ▼                     ▼  │
                         Crashed              Warm ─┘ (renderer hidup,
                           │                     │     tidak terlihat)
                           │ reload              │ tekanan RAM / idle lama
                           └────► Loading        ▼
                                              Frozen (JS ditahan,
                                                 renderer masih ada)
                                                 │
                                                 │ tekanan RAM lanjut
                                                 ▼
                                              Discarded (renderer dibuang;
                                                 state sesi di disk)
                                                 │
                                                 │ dipilih user
                                                 └────► Loading (restore)
```

| State | Renderer | JS/timer | RAM khas | Masuk karena | Keluar karena |
|---|---|---|---|---|---|
| Active | hidup, terlihat | jalan | penuh | dipilih user | pindah tab → Warm |
| Warm | hidup, tersembunyi | throttled | penuh–sedikit | baru ditinggalkan | dipilih → Active; idle/tekanan → Frozen/Discarded |
| Frozen | hidup, dibekukan | berhenti | lebih kecil (halaman bisa di-page-out) | governor | dipilih → Active; tekanan → Discarded |
| Discarded | tidak ada | tidak ada | metadata saja (≤4 KiB target) | governor/restore sesi | dipilih → Loading |
| Loading | hidup | jalan | naik | buka/restore/reload | selesai → Active/Warm; gagal → Crashed |
| Crashed | mati | — | metadata + laporan crash | renderer crash/OOM-kill | reload → Loading |

Aturan keras:

- Tab Active tidak pernah di-freeze/discard oleh governor.
- Restore sesi selalu membuat tab sebagai Discarded kecuali tab aktif
  terakhir; membuka browser dengan 500 tab tidak memuat 500 halaman.
- Tab strip di-virtualisasi: hanya tab terlihat di strip yang punya
  widget; favicon dari cache disk LRU terpisah dengan batas byte.
- Setiap transisi dicatat sebagai event core (`TabEvent`) agar bisa
  di-replay di tes dan ditampilkan di halaman diagnostik.

### 3.2 Anggaran RAM

Shell melaporkan: RAM fisik total, RAM tersedia, PSS per renderer,
PSS proses utama, PSS per ekstensi (§6.10). Core menghitung:

```text
anggaran_renderer = clamp(
    RAM_tersedia_untuk_browser
      - cadangan_proses_utama
      - cadangan_ekstensi
      - cadangan_OS (histeresis),
    minimum, maksimum_per_tier_perangkat)
```

Tier awal (disetel lewat benchmark, bukan harga mati):

| RAM perangkat | Renderer Warm maks | Strategi |
|---|---|---|
| ≤ 4 GB | 3–5 | discard agresif, freeze cepat |
| 8 GB | 6–10 | seimbang |
| ≥ 16 GB | 12–20 | longgar, tetap ada batas |
| Android/iOS | mengikuti batas OS | discard mengikuti peringatan memori OS |

Tekanan memori empat tingkat dengan histeresis agar tidak osilasi
(freeze→thaw berulang): `Normal`, `Elevated` (freeze Warm tertua),
`Critical` (discard Frozen/Warm tertua), `Emergency` (discard semua
yang boleh, termasuk yang baru ditinggalkan; Active tetap aman).
Naik tingkat segera; turun tingkat hanya setelah tekanan reda selama
interval tenang (mis. 30 dtk) dan pemakaian di bawah ambang bawah.

### 3.3 Skor pengorbanan (LRU berbobot)

Governor memilih korban dengan skor tertinggi untuk dibuang:

```text
skor = w_recency * umur_sejak_terakhir_dilihat
     + w_ram     * RAM_renderer
     + w_idle    * lama_tidak_terlihat
     - bonus_pin / bonus_audio / bonus_form / ...   (lihat pengecualian)
```

Bobot adalah konstanta core yang dites; perubahan bobot wajib lolos
simulasi 1.000 tab (§8) sebelum masuk.

### 3.4 Pengecualian (tidak boleh dibuang diam-diam)

Pengecualian keras — governor tidak freeze/discard:

- tab Active dan tab yang sedang dipilih/diseret user;
- audio/video sedang diputar dan terdengar (bukan muted), termasuk
  picture-in-picture dan media session aktif;
- unduhan yang dimiliki tab itu sedang berjalan;
- panggilan WebRTC / kamera / mikrofon / berbagi layar aktif;
- DevTools terbuka untuk tab itu;
- dialog modal halaman (`beforeunload` yang belum dijawab, prompt
  izin) sedang menunggu user.

Pengecualian lunak — ditahan selama mungkin, hanya dibuang pada
`Emergency` dan setelah state-nya tersimpan:

- tab ter-pin (pin berarti user menandainya penting);
- form kotor (input belum terkirim), editor web dengan dokumen belum
  tersimpan — shell/engine melaporkan flag `dirty_form` dari halaman;
- WebSocket/long-polling aktif, service worker halaman dengan push;
- tab yang baru saja ditinggalkan (< ambang, mis. 60 dtk) agar
  bolak-balik tab terasa instan.

Bila semua tab berpengecualian dan RAM tetap kritis, governor
mengembalikan aksi `WarnUser` (UI menyarankan menutup tab) — bukan
membuang tab audio/pin diam-diam. Kejujuran ini bagian dari mutu.

### 3.5 State tab discarded dan restore

Yang disimpan per tab (terenkripsi at-rest oleh shell via keychain;
core hanya melihat blob): URL + riwayat navigasi tab (judul+URL),
posisi scroll, zoom, pin/mute, grup tab, snapshot form ringan
(nilai input non-password; password tidak pernah disimpan governor),
favicon key. Restore bersifat malas: klik tab → Loading → pulihkan
scroll/form setelah load. Tab privat: state hanya di RAM, tidak
pernah ditulis ke disk; discard tab privat menyimpan state di RAM
terenkripsi kunci sesi dan menghapusnya saat jendela privat tutup.

### 3.6 Pseudocode governor (fungsi murni)

```rust
pub struct GovernorInput<'a> {
    pub now_ms: u64,
    pub tabs: &'a [TabSnapshot],       // state, ram, flags, last_seen
    pub budget: RamBudget,
    pub pressure: Pressure,
    pub active: TabId,
}
pub enum GovernorAction {
    Freeze(TabId), Discard(TabId), Thaw(TabId),
    WarnUser { reason: WarnReason }, Noop,
}
pub fn decide(input: &GovernorInput) -> Vec<GovernorAction> {
    // 1. Saring kandidat: bukan Active, bukan pengecualian keras.
    // 2. Hitung skor §3.3, urutkan menurun.
    // 3. Selama RAM renderer > anggaran dan kandidat tersisa:
    //    Elevated -> Freeze; Critical/Emergency -> Discard.
    //    Pengecualian lunak hanya disentuh pada Emergency.
    // 4. Masih di atas anggaran & tak ada kandidat -> WarnUser.
    // Deterministik: input sama -> aksi sama (dites property-based).
}
```

Shell memanggil `decide` saat: pindah tab, timer berkala, sinyal
tekanan memori OS, renderer crash, unduhan selesai, audio berhenti.


## 4. Prinsip sistem ekstensi

1. Ekstensi adalah kode pihak ketiga yang tidak tepercaya. Semua
   gerbang keamanan (tanda tangan, izin, batas arsip, isolasi profil)
   ditegakkan core, bukan diserahkan ke engine/shell.
2. Tidak ada instalasi diam-diam. Setiap instal/update yang menambah
   izin melewati persetujuan user dengan teks izin Bahasa Indonesia
   yang spesifik (bukan "mengakses data Anda" generik).
3. Kompatibilitas dinyatakan per API dan per shell (§6.9). Ekstensi
   yang butuh API tak tersedia tetap bisa dipasang bila API itu
   opsional; bila wajib, UI menjelaskan sebelum instal.
4. Tanpa VPN bawaan (keputusan Bos). Ekstensi kategori VPN/proxy
   diperlakukan seperti ekstensi lain lewat izin `proxy`; Ompong
   tidak menyediakan layanan VPN sendiri dan tidak mengklaimnya.

## 5. Alur instal dari Chrome Web Store

Jalur masuk yang didukung:

- **Dari halaman CWS**: shell mengenali halaman detail ekstensi di
  Chrome Web Store dan menampilkan tombol "Pasang di Ompong" pada
  chrome UI Ompong (bukan menyuntik tombol palsu ke halaman).
  Unduhan CRX memakai protokol update resmi Chromium
  (`clients2.google.com/service/update2/crx` dengan parameter id
  ekstensi dan versi produk) — jalur yang sama dipakai browser
  berbasis Chromium lain. Tidak membobol login/paywall/ekstensi
  berbayar; bila CWS menolak, user diberi tahu apa adanya.
- **Berkas `.crx` lokal** (seret-jatuh / buka berkas): verifikasi
  sama persis; sumber ditandai "berkas lokal" di UI.
- **Mode pengembang**: muat folder unpacked / `.zip`, ditandai jelas
  "mode pengembang", tidak pernah aktif secara bawaan, dan ekstensi
  unpacked tidak ikut update otomatis.
- **Update otomatis**: §6.8.

State machine instal (di core, shell mengeksekusi I/O):

```text
Requested -> Downloading -> Verifying (CRX3 §6.2)
  -> ParsingManifest (§6.4) -> CheckingCompatibility (§6.9)
  -> AwaitingConsent (daftar izin §6.5; user bisa batal)
  -> Staging (ekstrak ke folder sementara §6.3)
  -> Committing (rename atomik ke folder profil)
  -> Registered -> Enabled (atau Disabled bila user memilih)
Kegagalan di tahap mana pun -> Failed(alasan bertipe),
folder staging dibersihkan, instal lama (bila update) tetap utuh.
```

Aturan: unduhan dibatasi ukuran (mis. ≤ 200 MB, disetel), timeout,
dan hanya dari host update resmi untuk jalur CWS; redirect ke host
lain ditolak kecuali CDN resmi yang terdaftar. Hash dan id hasil
verifikasi dicatat di registry untuk audit.

## 6. Detail sistem ekstensi

### 6.1 Identitas ekstensi

`ExtensionId` adalah 32 karakter dari alfabet `a`–`p`, diturunkan
dari 16 byte pertama SHA-256 kunci publik pengembang (SPKI DER):
setiap nibble heksadesimal `0`–`f` dipetakan ke `a`–`p`. Id ini
kunci registry, folder instal, origin `chrome-extension://<id>/`,
dan `allowed_origins` native messaging. Id dari URL CWS harus sama
dengan id hasil verifikasi CRX; beda = tolak.

### 6.2 Verifikasi CRX3

Format CRX3: magic `Cr24`, versi `3` (u32 LE), panjang header
(u32 LE), header protobuf `CrxFileHeader`, lalu payload ZIP.

Isi header yang relevan:

- `sha256_with_rsa` (field 2, berulang): bukti {kunci publik SPKI
  DER, tanda tangan RSA PKCS#1 v1.5 SHA-256};
- `sha256_with_ecdsa` (field 3, berulang): bukti {kunci publik SPKI
  DER, tanda tangan ECDSA P-256 SHA-256};
- `verified_contents` (field 4, opsional): daftar hash berkas
  bertanda tangan (dipakai bila ada; ketidakcocokan = tolak);
- `signed_header_data` (field 10000): protobuf berisi `crx_id`
  (field 1, 16 byte).

Algoritme verifikasi (core murni, kripto diinjeksi §2.1):

```rust
pub fn verify_crx3(bytes: &[u8], crypto: &dyn SignatureVerifier,
                   expected_id: Option<&ExtensionId>)
    -> Result<VerifiedCrx, CrxError>
{
    // 1. Magic "Cr24", versi == 3. CRX2 ditolak dengan pesan jelas
    //    (Chrome sendiri sudah meninggalkannya).
    // 2. header_len wajar (mis. <= 1 MiB) dan tidak melampaui berkas.
    // 3. Parse protobuf header secara ketat: field tak dikenal
    //    diabaikan hanya bila tidak kritis; duplikat signed_header_data
    //    = tolak.
    // 4. signed_header_data wajib ada; crx_id tepat 16 byte.
    // 5. Data yang ditandatangani =
    //      "CRX3 SignedData\0"
    //      || u32_le(len(signed_header_data))
    //      || signed_header_data
    //      || payload_zip
    // 6. Minimal satu bukti (RSA atau ECDSA) harus valid atas data
    //    itu. Bukti yang rusak formatnya = tolak keseluruhan berkas
    //    (jangan "lewati yang gagal").
    // 7. Bukti pengembang: kunci publik yang SHA-256-nya 16 byte
    //    pertama == crx_id. Tanpa bukti pengembang yang cocok =
    //    tolak. (Bukti tambahan, mis. dari store, boleh ada.)
    // 8. ExtensionId dari crx_id; bila expected_id ada dan beda =
    //    tolak (mencegah substitusi ekstensi lain).
    // 9. Payload ZIP diteruskan ke zip_guard (§6.3); manifest di
    //    akar ZIP wajib ada.
}
```

Catatan keamanan: verifikasi membuktikan berkas ditandatangani
pemegang kunci pengembang dan tidak diubah; itu **bukan** bukti
ekstensi aman. Karena itu gerbang izin (§6.5) dan isolasi tetap
wajib. Kunci lemah ditolak: RSA < 2048 bit, kurva selain P-256.

### 6.3 Keamanan ekstraksi ZIP

Semua pemeriksaan dilakukan core atas daftar entri sebelum shell
menulis satu byte pun ke disk:

- batas: jumlah entri (mis. ≤ 10.000), ukuran total terkompresi dan
  tak terkompresi (mis. ≤ 200 MB / ≤ 500 MB), rasio kompresi per
  berkas dan total (anti zip-bomb), ukuran satu berkas;
- path: normalisasi `/`; tolak path absolut, drive Windows (`C:`),
  UNC, komponen `..`, backslash sebagai pemisah, NUL, nama kosong,
  dan entri yang setelah normalisasi keluar folder tujuan
  (zip-slip);
- tipe entri: tolak symlink, hardlink, fifo, device, socket
  (mode Unix); hanya berkas reguler dan direktori;
- duplikat: tolak entri ganda dan tabrakan case-insensitive
  (`A.js` vs `a.js`) agar perilaku sama di semua OS;
- nama harus UTF-8 valid; `manifest.json` tepat di akar;
- berkas eksekutabel ditandai; ekstensi tidak boleh menaruh biner
  yang dijalankan otomatis — native host hanya lewat nativeMessaging
  terdaftar terpisah (§6.6);
- ekstrak ke staging, lalu rename atomik; berkas hasil ekstrak
  read-only bagi proses ekstensi.

### 6.4 Manifest MV2 dan MV3

Parser core menerima keduanya, menormalisasi ke model internal satu
bentuk, dan melaporkan peringatan kompatibilitas (bukan menolak
diam-diam) untuk field yang tak didukung shell tujuan.

| Aspek | MV2 | MV3 | Normalisasi core |
|---|---|---|---|
| Background | `background.scripts` / `page`, bisa `persistent` | `background.service_worker` | `BackgroundKind::{Page{persistent}, ServiceWorker}` |
| Toolbar | `browser_action`, `page_action` | `action` | `Action` tunggal + flag page-action |
| Host izin | di dalam `permissions` | `host_permissions` terpisah | daftar match pattern terpisah |
| Opsional | `optional_permissions` | + `optional_host_permissions` | dua daftar opsional |
| Web accessible | daftar string | daftar objek {resources, matches} | bentuk objek |
| CSP | string bebas (longgar) | dibatasi, tanpa `unsafe-eval` untuk halaman ekstensi | validasi ketat MV3; MV2 diberi peringatan |
| Jaringan | `webRequestBlocking` | `declarativeNetRequest` | lihat §6.5 |
| Kode jarak jauh | diizinkan terbatas | dilarang | MV3: tolak eval/kode remote sesuai aturan |

Field yang wajib dipahami parser: `manifest_version`, `name`
(termasuk `__MSG_...__` + `_locales`), `version` (1–4 bagian angka),
`description`, `icons`, `default_locale`, `action`/`browser_action`
(`default_popup`, `default_icon`, `default_title`, `default_state`),
`options_page` / `options_ui` (`page`, `open_in_tab`),
`content_scripts`, `permissions`, `host_permissions`,
`optional_permissions`, `optional_host_permissions`,
`background`, `web_accessible_resources`,
`content_security_policy`, `commands`, `context_menus` (lewat API),
`devtools_page`, `side_panel`, `omnibox.keyword`, `sandbox.pages`,
`externally_connectable`, `incognito` (`spanning`/`split`/
`not_allowed`), `minimum_chrome_version`, `update_url`, `key`
(untuk unpacked agar id stabil), `storage.managed_schema`,
`declarative_net_request.rule_resources`, `host_permissions` untuk
`cookies`/`scripting`, `author`, `homepage_url`.

Validasi: `manifest_version` hanya 2 atau 3; `version` format
benar; ikon/popup/options yang dirujuk harus ada di paket; match
pattern valid (§6.5); nama tidak kosong setelah lokalisasi. Field
tak dikenal: dicatat sebagai peringatan kompatibilitas, bukan error,
kecuali field keamanan yang salah bentuk.


### 6.5 Katalog izin lengkap

Setiap izin punya: risiko (Rendah/Sedang/Tinggi/Kritis), teks
persetujuan Bahasa Indonesia, dan syarat host permission. Router
core menolak panggilan API tanpa izin yang sesuai, walaupun shim JS
di shell sudah menyembunyikannya (defense in depth).

| Izin | Risiko | Makna untuk user / catatan |
|---|---|---|
| `activeTab` | Rendah | Akses tab aktif hanya saat user mengklik ekstensi/shortcut |
| `alarms` | Rendah | Timer berkala |
| `audio` | Sedang | Mengatur perangkat audio (ChromeOS terutama) |
| `background` | Sedang | Berjalan sejak browser dibuka (MV2) |
| `bookmarks` | Tinggi | Membaca/mengubah bookmark |
| `browsingData` | Tinggi | Menghapus data penjelajahan |
| `captivePortal` | Sedang | Mendeteksi portal login jaringan |
| `certificateProvider` | Kritis | Menyediakan sertifikat klien (enterprise) |
| `clipboardRead` | Tinggi | Membaca clipboard |
| `clipboardWrite` | Sedang | Menulis clipboard |
| `contentSettings` | Tinggi | Mengubah pengaturan situs (cookie, JS, plugin) |
| `contextMenus` | Rendah | Item menu klik-kanan |
| `cookies` | Kritis | Membaca/mengubah cookie; wajib + host permission untuk domainnya |
| `debugger` | Kritis | Protokol DevTools: kendali penuh tab; peringatan khusus, banner saat aktif |
| `declarativeContent` | Sedang | Menampilkan aksi berdasarkan isi halaman |
| `declarativeNetRequest` | Tinggi | Aturan blokir/redirect/header jaringan (§6.5.2) |
| `declarativeNetRequestWithHostAccess` | Tinggi | DNR yang butuh host permission |
| `declarativeNetRequestFeedback` | Sedang | Laporan aturan DNR yang cocok (debug) |
| `desktopCapture` | Kritis | Menangkap layar/jendela |
| `devtools` | Sedang | Panel di DevTools |
| `dns` | Sedang | Resolusi DNS |
| `documentScan` | Tinggi | Pemindai dokumen |
| `downloads` | Tinggi | Mengunduh dan mengelola unduhan |
| `downloads.open` | Tinggi | Membuka berkas hasil unduhan |
| `downloads.ui` | Rendah | Menyembunyikan UI unduhan bawaan |
| `enterprise.*` | Kritis | API enterprise; ditolak di build konsumen kecuali kebijakan admin |
| `experimental` | Kritis | API eksperimental; hanya mode pengembang |
| `favicon` | Rendah | Favicon situs |
| `fileBrowserHandler` / `fileSystemProvider` | Tinggi | Penangan berkas (ChromeOS terutama) |
| `fontSettings` | Sedang | Pengaturan font |
| `gcm` | Sedang | Push messaging lama |
| `geolocation` | Tinggi | Lokasi perangkat |
| `history` | Tinggi | Membaca/mengubah riwayat |
| `identity` | Tinggi | OAuth identitas; token tidak pernah dicatat di log |
| `idle` | Rendah | Status idle pengguna |
| `loginState` | Sedang | Status login (ChromeOS) |
| `management` | Kritis | Mengelola ekstensi lain; tidak boleh memasang/menghapus tanpa persetujuan user |
| `nativeMessaging` | Kritis | Berbicara dengan program native di komputer (§6.6) |
| `notifications` | Sedang | Notifikasi desktop |
| `offscreen` | Sedang | Dokumen offscreen MV3 (audio/DOM) |
| `pageCapture` | Tinggi | Menyimpan halaman sebagai MHTML |
| `platformKeys` | Kritis | Kunci platform/sertifikat |
| `power` | Sedang | Mencegah tidur |
| `printerProvider` / `printing` / `printingMetrics` | Tinggi | Pencetakan |
| `privacy` | Tinggi | Mengubah pengaturan privasi browser |
| `processes` | Tinggi | Info proses |
| `proxy` | Kritis | Mengarahkan lalu lintas lewat proxy pilihan ekstensi |
| `readingList` | Sedang | Daftar bacaan |
| `scripting` | Tinggi | Menyuntik JS/CSS; wajib + host permission atau `activeTab` |
| `search` | Sedang | Mesin pencari bawaan |
| `sessions` | Tinggi | Tab/jendela yang baru ditutup |
| `sidePanel` | Rendah | Panel samping |
| `storage` | Rendah | Penyimpanan ekstensi (kuota §6.10) |
| `system.cpu` / `system.memory` / `system.display` / `system.storage` | Sedang | Info perangkat |
| `tabCapture` | Kritis | Menangkap audio/video tab |
| `tabGroups` | Sedang | Grup tab |
| `tabs` | Tinggi | URL/judul semua tab; tanpa izin ini field sensitif disensor router |
| `topSites` | Tinggi | Situs teratas |
| `tts` / `ttsEngine` | Sedang | Text-to-speech |
| `unlimitedStorage` | Sedang | Kuota storage diperbesar; tetap ada batas anti-penyalahgunaan |
| `vpnProvider` | Kritis | Hanya ChromeOS; di platform lain dinyatakan tidak tersedia |
| `wallpaper` | Sedang | Wallpaper (ChromeOS) |
| `webNavigation` | Tinggi | Peristiwa navigasi semua frame |
| `webRequest` | Tinggi | Mengamati permintaan jaringan (butuh host permission) |
| `webRequestBlocking` | Kritis | Memblokir/mengubah permintaan (MV2; MV3 diganti DNR) |
| `webRequestAuthProvider` | Kritis | Menjawab tantangan autentikasi |
| Host permission (match pattern) | Tinggi–Kritis | Membaca/mengubah data di situs yang cocok; `<all_urls>` = Kritis, teks persetujuan menyebut "semua situs" |

Izin yang tidak ada di katalog: ditolak saat instal dengan pesan
jelas, bukan diabaikan — ekstensi tidak boleh mengira ia punya akses
yang sebenarnya tidak diberikan.

#### 6.5.1 Izin opsional dan host permission

- `optional_permissions` / `optional_host_permissions`: tidak
  diberikan saat instal; ekstensi meminta saat runtime lewat
  `chrome.permissions.request`, UI Ompong menampilkan persetujuan
  yang sama seperti instal. User bisa mencabut kapan pun di halaman
  pengelolaan; pencabutan langsung berlaku (router menolak panggilan
  berikutnya, content script baru tidak disuntik).
- Match pattern grammar: `<scheme>://<host>/<path>`, skema `http`,
  `https`, `file`, `ftp`, `ws`, `wss`, `*` (= http/https), host
  `*`, `*.domain`, atau hostname persis, path pola `*`; khusus
  `<all_urls>`. Parser core menolak pola cacat dan pola yang lebih
  luas dari yang dinyatakan (mis. host `*` tanpa skema).
- Akses file lokal (`file://`) adalah izin terpisah yang harus
  diaktifkan user per ekstensi ("Izinkan akses ke URL berkas"),
  bawaan mati, seperti Chrome.
- `activeTab` memberi host permission sementara pada tab aktif
  setelah gestur user; dicabut saat tab navigasi ke origin lain
  atau ditutup.

#### 6.5.2 Content scripts, scripting, cookies, webRequest, DNR

- **Content scripts** (deklaratif): `matches`, `exclude_matches`,
  `include_globs`/`exclude_globs`, `js`/`css` berurutan, `run_at`
  (`document_start`/`document_end`/`document_idle`), `all_frames`,
  `match_about_blank`, `match_origin_as_fallback`, `world`
  (`ISOLATED` bawaan, `MAIN` hanya MV3 dengan host permission).
  Injeksi hanya bila match pattern cocok **dan** host permission
  efektif ada. Content script tidak dapat mengakses API
  `chrome.*` penuh; hanya subset (runtime messaging, storage,
  i18n) lewat router.
- **`scripting`** (programatik): `executeScript`, `insertCSS`/
  `removeCSS`, `registerContentScripts` dinamis (disimpan per
  profil, ikut aturan izin yang sama). Fungsi yang diserialisasi
  tidak boleh membawa closure; argumen dibatasi ukuran.
- **`cookies`**: `get/getAll/set/remove/getAllCookieStores` hanya
  untuk domain yang host permission-nya dimiliki; cookie privat dan
  reguler adalah store terpisah; cookie `HttpOnly` tetap bisa
  diakses API ini (itulah gunanya) sehingga risikonya Kritis dan
  teks persetujuan menyebutnya. Perubahan cookie dipancarkan
  `cookies.onChanged` hanya untuk domain yang diizinkan.
- **`webRequest`**: MV2 boleh blocking (cancel/redirect/ubah
  header) dengan `webRequestBlocking`; MV3 hanya mengamati
  (`onBeforeRequest` dll. tanpa keputusan), kecuali jalur
  `webRequestBlocking` untuk ekstensi kebijakan. `extraHeaders`
  dan akses header sensitif (`Cookie`, `Authorization`) hanya
  dengan host permission yang cocok. Listener yang lambat diberi
  timeout; MV2 blocking yang menggantung tidak boleh menggantung
  navigasi selamanya.
- **`declarativeNetRequest`**: ruleset statis dari manifest +
  aturan dinamis/sesi dari API, dengan batas jumlah aturan sesuai
  kuota Chrome (statis puluhan ribu, dinamis/sesi ribuan — angka
  persis mengikuti spesifikasi dan dites). Aksi: `block`, `allow`,
  `allowAllRequests`, `redirect`, `upgradeScheme`, `modifyHeaders`.
  Kondisi: `urlFilter`, `regexFilter` (RE2, tanpa backtracking —
  regex dari ekstensi tidak boleh jadi ReDoS), `resourceTypes`,
  `initiatorDomains`/`requestDomains` dan pengecualiannya,
  `domainType`, metode, tab id. Prioritas + urutan aksi
  (`allow`/`allowAllRequests` mengalahkan `block` pada prioritas
  sama) mengikuti semantik Chrome dan dites dengan vektor kasus.
  Matcher adalah fungsi murni core dengan indeks agar 30 ribu
  aturan tidak memperlambat setiap permintaan; benchmark wajib.

### 6.6 Native messaging

- Host native didaftarkan di luar ekstensi (manifest host JSON di
  lokasi per OS: registry Windows, folder `NativeMessagingHosts`
  macOS/Linux) dengan `allowed_origins` berisi
  `chrome-extension://<id>/` persis; wildcard ditolak.
- Izin `nativeMessaging` Kritis; persetujuan menyebut nama host
  yang akan dihubungi saat koneksi pertama.
- Framing stdio: panjang u32 LE + JSON; batas pesan masuk 1 MiB,
  keluar 64 MiB; proses host dijalankan tanpa shell, argumen tetap,
  lingkungan dibersihkan, dan dimatikan saat port tutup/browser
  keluar. Host tidak pernah dijalankan untuk ekstensi yang
  dinonaktifkan atau di jendela privat tanpa opt-in.
- Di shell tanpa dukungan (iOS/Android/WebView2 terbatas):
  dinyatakan tidak tersedia di matriks kapabilitas.


### 6.7 Permukaan UI ekstensi

- **Popup** (`action.default_popup`): dibuka dari toolbar/shortcut,
  ukuran dibatasi (min/maks mengikuti Chrome, mis. maks 800x600),
  ditutup saat fokus hilang, konteksnya terpisah dan umurnya
  pendek — state tidak boleh diasumsikan awet. `setPopup` dinamis
  per tab didukung.
- **Badge**: `setBadgeText` (dipotong wajar), `setBadgeBackgroundColor`,
  per tab atau global; badge tidak boleh menutupi ikon pin user.
- **Options**: `options_ui.page` dibuka sebagai tab atau dialog
  sesuai `open_in_tab`; tautan "Opsi" di halaman pengelolaan.
- **Pin toolbar**: user mem-pin/unpin ekstensi per profil; urutan
  pin tersimpan di `ompong-ui-state` (murni, dites). Ekstensi baru
  masuk menu ekstensi, tidak otomatis memenuhi toolbar — kecuali
  user memilih pin saat instal.
- **Context menu**: `chrome.contextMenus` dengan konteks `page`,
  `selection`, `link`, `image`, `editable`, `action`, dsb.;
  `documentUrlPatterns`/`targetUrlPatterns` dihormati; klik
  diteruskan sebagai event dengan info seleksi hanya bila izin
  yang relevan ada.
- **Shortcut** (`commands`): `suggested_key` per OS, konflik antar
  ekstensi/browser diselesaikan UI pengaturan shortcut; perintah
  khusus `_execute_action` membuka popup. Shortcut global
  (`global: true`) hanya desktop dan butuh persetujuan.
- **Side panel, omnibox, devtools panel, halaman ekstensi**
  (`chrome-extension://<id>/...`): didukung sesuai kapabilitas
  shell; halaman ekstensi tidak bisa diakses situs web kecuali
  dinyatakan di `web_accessible_resources` dengan `matches` yang
  cocok (MV3).
- **Halaman pengelolaan** (`ompong://extensions`): daftar per
  profil, aktif/nonaktif, izin yang diberikan + cabut izin
  opsional, akses file, akses privat, pin, opsi, hapus, sumber
  instal (CWS/berkas/unpacked), versi, pemakaian RAM (§6.10),
  dan peringatan kompatibilitas.

### 6.8 Update, per-profil, dan mode privat

Update:

- Sumber: `update_url` manifest atau layanan update CWS; protokol
  gupdate (XML/JSON) dengan id + versi terpasang. Pemeriksaan
  berkala dengan jitter, dan manual "Perbarui sekarang".
- **Anti-downgrade**: versi baru harus lebih tinggi (perbandingan
  1–4 komponen angka) dari terpasang. Versi sama/lebih rendah
  ditolak, kecuali perbaikan instal rusak yang ditandatangani kunci
  yang sama dan disetujui user. Id/kunci berubah = ekstensi lain,
  bukan update.
- **Izin baru**: diff izin wajib + host permission antara versi
  lama dan baru dihitung core. Bila ada penambahan, update
  diunduh tetapi **tidak diaktifkan**; ekstensi lama tetap jalan
  (atau dinonaktifkan bila user memilih) sampai user menyetujui
  izin baru. Izin opsional baru tidak memblokir update.
  Pengurangan izin langsung berlaku.
- **Atomik + rollback**: versi baru di-staging, diverifikasi CRX3
  penuh, diaktifkan, lalu health-check (service worker/background
  start, manifest terbaca). Gagal → kembali ke versi lama, user
  diberi tahu. Data `storage` tidak ikut terhapus update.
- Update tidak pernah mengubah status pin/privat/file-access user.

Per-profil dan privat:

- Registry instal, izin yang diberikan, pin, dan storage ekstensi
  adalah **per profil**. Memasang di profil A tidak memasang di B.
- Mode privat: ekstensi **mati secara bawaan**; user opt-in per
  ekstensi ("Izinkan di mode privat"). `incognito: not_allowed`
  dihormati; `spanning` satu konteks bersama, `split` konteks
  terpisah dengan storage privat yang dibuang saat jendela privat
  terakhir tutup.
- Di privat: content script hanya untuk ekstensi opt-in, cookie/
  history API melihat store privat saja, dan tidak ada jejak
  storage/history yang ditulis ke profil reguler.
- Menghapus ekstensi menghapus folder + storage-nya di profil itu,
  setelah konfirmasi yang menyebut data yang ikut hilang.

### 6.9 Matriks kapabilitas per shell (jujur)

| Kemampuan | CEF/fork Chromium desktop | WebView2 (Win) | WKWebView macOS | WebKitGTK Linux | Android WebView | iOS WKWebView |
|---|---|---|---|---|---|---|
| Content script isolated world | Ya | Shim JS terbatas | Shim terbatas | Shim terbatas | Shim sangat terbatas | Tidak |
| Popup/badge/options/pin | Ya | Ya (UI Ompong) | Ya | Ya | Sebagian UI | Tidak |
| Service worker MV3 | Ya | Emulasi terbatas | Emulasi terbatas | Emulasi terbatas | Tidak | Tidak |
| `storage`, `alarms`, `runtime` messaging | Ya | Ya (host Ompong) | Ya | Ya | Sebagian | Tidak |
| `cookies`, `tabs`, `history`, `bookmarks` | Ya | Ya (host Ompong, data Ompong) | Ya | Ya | Sebagian | Tidak |
| `scripting` | Ya | Sebagian | Sebagian | Sebagian | Terbatas | Tidak |
| DNR | Ya | Ya (matcher core di jalur jaringan Ompong bila bisa mencegat) | Sebagian (content blocker rules) | Sebagian | Sebagian | Content blocker bawaan saja |
| `webRequest` blocking MV2 | Ya | Tidak penuh | Tidak | Sebagian | Tidak | Tidak |
| `nativeMessaging` | Ya | Ya (host Ompong) | Ya | Ya | Tidak | Tidak |
| `debugger`, `tabCapture`, `desktopCapture` | Ya/sebagian | Tidak | Tidak | Sebagian | Tidak | Tidak |
| `proxy`, `privacy`, `contentSettings` | Ya | Sebagian | Sebagian | Sebagian | Tidak | Tidak |

Baris "Ya (host Ompong)" berarti API diimplementasikan proses
Ompong sendiri di atas data browser, bukan oleh engine — inilah
nilai core+router murni. UI instal menampilkan ringkasan matriks
ini untuk ekstensi yang bersangkutan sebelum user memasang.

### 6.10 RAM dan kuota per ekstensi

- Akuntansi: PSS service worker/background + halaman ekstensi
  (popup/options/side panel) + atribusi content script per tab
  (perkiraan dari heap frame). Ditampilkan per ekstensi di
  pengelola tugas Ompong dan halaman pengelolaan.
- Anggaran ekstensi terpisah dari anggaran tab (§3.2); ekstensi
  yang melewati anggaran diberi peringatan, service worker-nya
  dihentikan lebih dulu (ia memang dirancang bisa bangun lagi
  oleh event), background page persisten MV2 adalah kandidat
  pertama untuk ditawarkan dinonaktifkan ke user — tidak dimatikan
  diam-diam bila ia memegang state.
- Siklus hidup MV3: service worker bangun oleh event, tidur setelah
  idle (mengikuti perilaku Chrome ±30 dtk); alarm dan pesan adalah
  jalur bangun yang sah. Core memodelkan ini agar tes bisa
  memastikan ekstensi tidak mengasumsikan worker abadi.
- Kuota storage: `storage.local`/`sync`/`session`/`managed`
  mengikuti batas Chrome (sync paling ketat, per item dan total);
  `unlimitedStorage` menaikkan batas lokal tetapi tetap ada plafon
  anti-penyalahgunaan dan laporan pemakaian disk per ekstensi.
- Content script di 100 tab tidak boleh berarti 100 salinan kode
  berat: shell berbagi bytecode/cache script; governor membuang
  tab berarti membuang content script-nya juga.

## 7. Kebijakan privasi dan jaringan yang bisa dites di core

Semua keputusan berikut adalah fungsi murni
`decide(request_ctx, policy) -> Decision` di `ompong-core::policy`,
dengan vektor tes; shell/engine hanya mengeksekusi.

```rust
pub struct RequestCtx {
    pub url: Url, pub initiator_origin: Option<Origin>,
    pub resource_type: ResourceType, pub tab: TabId,
    pub private_mode: bool, pub extension: Option<ExtensionId>,
}
pub enum Decision {
    Allow, Block(BlockReason), UpgradeToHttps,
    StripHeaders(&'static [&'static str]), // mis. Referer penuh
}
```

Kebijakan bawaan yang dirancang:

- **Tanpa VPN, tanpa proxy diam-diam.** Jaringan langsung; proxy
  hanya bila user/ekstensi berizin `proxy` mengaturnya, dan status
  proxy selalu terlihat di UI.
- **DNS over HTTPS**: mode bawaan mengikuti resolver sistem dengan
  opsi DoH (provider pilihan user); mode privat tidak membocorkan
  query ke cache disk. Kebijakan memilih resolver adalah data,
  dites; transport-nya shell.
- **Cookie pihak ketiga**: diblokir/dipartisi secara bawaan;
  pengecualian per situs oleh user. Cookie di privat tidak pernah
  persisten.
- **Pelacak**: daftar blokir format filter-list umum dimuat sebagai
  data berversi; matcher core (domain + pola) dites dengan vektor,
  termasuk tidak memblokir first-party yang sama. Jumlah yang
  diblokir ditampilkan per tab; user bisa mematikan per situs.
- **Fingerprinting**: permukaan yang dikurangi dinyatakan eksplisit
  per shell (yang tidak bisa dikurangi engine tidak diklaim).
- **Referrer**: kirim origin saja untuk lintas-origin; tidak ada
  referrer dari HTTPS ke HTTP.
- **Mixed content**: subresource HTTP di halaman HTTPS di-upgrade
  atau diblokir; tidak ada "tetap muat" diam-diam.
- **Izin situs** (kamera, mikrofon, lokasi, notifikasi, clipboard):
  keputusan per origin disimpan per profil; privat = hanya sesi.
  Permintaan dari ekstensi melewati gerbang izin ekstensi **dan**
  izin situs.
- **Unduhan**: tipe berkas berbahaya diperingatkan, sumber unduhan
  ditampilkan, berkas tidak dijalankan otomatis; unduhan privat
  tidak masuk riwayat unduhan.
- **Data profil**: enkripsi at-rest dengan kunci di keychain OS;
  core hanya menangani blob terenkripsi. Sinkronisasi (bila kelak
  ada) harus end-to-end terenkripsi dan opt-in — di luar cakupan
  rancangan ini, tidak diklaim.
- **Log**: tidak mencatat URL penuh, token, cookie, atau isi form
  di log diagnostik; redaksi adalah fungsi core yang dites.
- **Telemetri**: bawaan mati. Bila kelak diusulkan, opt-in eksplisit
  dan daftar datanya dipublikasikan di UI.


## 8. Daftar unit test core

Semua tes di bawah berjalan tanpa OS/engine (fixture dibuat
`ompong-testkit`, termasuk CRX bertanda tangan kunci uji buatan
sendiri). Fuzz target untuk setiap parser yang menerima byte dari
luar: CRX header, ZIP directory, manifest JSON, match pattern,
aturan DNR, filter list.

**Governor tab**
1. Transisi state machine sah/tidak sah (Active tidak pernah
   di-discard; Crashed hanya ke Loading).
2. LRU: korban adalah yang paling lama tidak dilihat di antara
   yang setara.
3. Pengecualian keras: audio, unduhan, WebRTC, DevTools, dialog
   tidak pernah dipilih, termasuk pada Emergency.
4. Pengecualian lunak: pin/form kotor hanya disentuh pada
   Emergency; tanpa kandidat → `WarnUser`.
5. Histeresis tekanan: naik segera, turun hanya setelah interval
   tenang; tidak ada osilasi freeze/thaw pada input bergetar.
6. Anggaran per tier RAM; RAM renderer hasil `decide` ≤ anggaran
   atau `WarnUser` terbit.
7. Simulasi 1.000 tab campuran: deterministik, waktu `decide`
   terukur, metadata per tab discarded ≤ target.
8. Restore sesi: semua tab Discarded kecuali aktif; tab privat
   tidak menghasilkan blob disk.
9. Snapshot form tidak pernah memuat field password.

**CRX3 dan ZIP**
10. CRX3 RSA valid diterima; ECDSA P-256 valid diterima.
11. Satu byte payload diubah → tanda tangan gagal → tolak.
12. `crx_id` tidak cocok dengan kunci pengembang → tolak.
13. `expected_id` beda dari id CRX → tolak.
14. Magic salah, versi 2, header_len melampaui berkas, header
    raksasa → tolak tanpa alokasi berlebihan.
15. Bukti rusak format di samping bukti valid → tolak keseluruhan.
16. RSA 1024-bit → tolak.
17. Zip-slip (`../`, absolut, `C:\`, UNC, backslash) → tolak.
18. Symlink/hardlink/fifo/device → tolak.
19. Zip-bomb: rasio dan total tak terkompresi melewati batas →
    tolak sebelum ekstrak.
20. Entri duplikat dan tabrakan case-insensitive → tolak.
21. `manifest.json` tidak di akar → tolak; nama non-UTF8 → tolak.
22. Fuzz parser CRX/ZIP: tidak panic, tidak OOM.

**Manifest dan izin**
23. MV2 dan MV3 contoh ternormalisasi ke model yang sama.
24. `manifest_version` 1/4, `version` cacat, ikon/popup hilang →
    error bertipe yang tepat.
25. Izin tak dikenal → tolak instal; izin dikenal semua ada di
    katalog (tes kelengkapan katalog terhadap daftar API).
26. Match pattern: valid/invalid, `<all_urls>`, `*.domain`,
    skema `*`, path; pola yang cocok dan tidak cocok (vektor).
27. `activeTab`: memberi akses setelah gestur, cabut saat navigasi
    lintas-origin/tutup tab.
28. Izin opsional: minta, beri, cabut; panggilan API sesudah
    cabut ditolak router.
29. Router: panggilan tanpa izin ditolak; field sensitif `tabs`
    tersensor tanpa izin `tabs`; content script hanya subset API.
30. Content script matching: `matches`/`exclude_matches`/glob,
    `all_frames`, `run_at`, world ISOLATED vs MAIN.
31. `cookies`: domain di luar host permission ditolak; store
    privat terpisah.
32. `scripting`: tanpa host permission/`activeTab` ditolak;
    registrasi dinamis ikut aturan yang sama.
33. DNR: prioritas dan urutan aksi, `urlFilter`/`regexFilter`,
    `modifyHeaders`, batas jumlah aturan, regex jahat tidak
    menggantung (RE2), benchmark 30 ribu aturan.
34. `webRequest`: MV3 blocking ditolak; header sensitif hanya
    dengan host permission.
35. Native messaging: framing, batas 1 MiB/64 MiB, `allowed_origins`
    wildcard ditolak, host tidak jalan untuk ekstensi nonaktif.

**Update, profil, privat**
36. Anti-downgrade: versi sama/lebih rendah ditolak; kunci berubah
    ditolak.
37. Izin baru pada update → tidak diaktifkan sebelum persetujuan;
    izin berkurang langsung berlaku; opsional baru tidak memblokir.
38. Rollback: health-check gagal → versi lama aktif lagi, storage
    utuh.
39. Instal per profil terisolasi; privat bawaan mati, opt-in
    bekerja, `incognito: not_allowed` dihormati, storage privat
    dibuang saat jendela tutup.
40. Hapus ekstensi menghapus storage profil itu saja.

**Kebijakan privasi/jaringan**
41. Cookie pihak ketiga diblokir/dipartisi; pengecualian per situs.
42. Referrer lintas-origin hanya origin; HTTPS→HTTP tanpa referrer.
43. Mixed content di-upgrade/diblokir sesuai kebijakan.
44. Filter pelacak: cocok/tidak cocok, first-party tidak terblokir,
    matikan per situs bekerja.
45. Izin situs per origin; privat hanya sesi.
46. Redaksi log: URL/token/cookie tidak muncul di output log.
47. Keputusan kebijakan deterministik (property-based).

**UI state murni**
48. Pin/unpin dan urutan toolbar per profil; badge per tab/global;
    konflik shortcut terdeteksi; tab strip virtual untuk 1.000 tab
    hanya membuat widget yang terlihat.

## 9. Matriks kompatibilitas 50 kategori ekstensi

Ini matriks **target uji**, bukan klaim sudah lulus. Setiap kategori
diuji dengan minimal satu ekstensi nyata dari CWS (dipilih saat
pengujian, dicatat nama+versi+id), pada shell CEF desktop sebagai
acuan penuh dan shell WebView sebagai pembanding jujur. Kriteria
lulus per kategori: instal dari CWS, persetujuan izin benar, fungsi
inti kategori bekerja, popup/options terbuka, update tidak merusak,
hapus bersih, RAM terukur. Hasil dicatat lulus/sebagian/gagal +
API yang kurang.

| # | Kategori | API penentu | Acuan CEF | Shell WebView |
|---|---|---|---|---|
| 1 | Pemblokir iklan (DNR) | `declarativeNetRequest`, host `<all_urls>` | Target penuh | Sebagian |
| 2 | Pemblokir iklan MV2 lama | `webRequestBlocking` | Sebagian (kebijakan MV2) | Gagal jujur |
| 3 | Manajer kata sandi | content script, `storage`, `activeTab`, clipboard | Target penuh | Sebagian |
| 4 | Autentikator 2FA/TOTP | `storage`, popup | Target penuh | Target penuh |
| 5 | Penerjemah halaman/seleksi | content script, `contextMenus` | Target penuh | Sebagian |
| 6 | Pemeriksa tata bahasa | content script editable, host luas | Target penuh | Sebagian |
| 7 | Mode gelap halaman | content script CSS, `scripting` | Target penuh | Sebagian |
| 8 | Manajer tab/sesi | `tabs`, `tabGroups`, `sessions` | Target penuh | Sebagian |
| 9 | Penyimpan sesi/tab tertutup | `sessions`, `storage` | Target penuh | Sebagian |
| 10 | Screenshot halaman | `tabs.captureVisibleTab`, `downloads` | Target penuh | Sebagian |
| 11 | Perekam layar/tab | `tabCapture`, `desktopCapture` | Sebagian | Gagal jujur |
| 12 | Pengunduh video/media | `webRequest` observasi, `downloads` | Sebagian | Sebagian |
| 13 | Kliping catatan (web clipper) | content script, `identity` | Target penuh | Sebagian |
| 14 | Pemeriksa email | `alarms`, `notifications`, `identity` | Target penuh | Target penuh |
| 15 | Kalender/pengingat | `alarms`, `notifications` | Target penuh | Target penuh |
| 16 | VPN/proxy switcher | `proxy`, `privacy` | Sebagian | Sebagian/gagal |
| 17 | Editor cookie | `cookies`, host permission | Target penuh | Target penuh (host Ompong) |
| 18 | User-agent switcher | DNR `modifyHeaders` / `webRequest` | Target penuh | Sebagian |
| 19 | Penampil JSON | content script, DNR redirect | Target penuh | Sebagian |
| 20 | DevTools framework (React/Vue) | `devtools`, content script MAIN | Sebagian | Gagal jujur |
| 21 | Pembaca aksesibilitas/reader | content script, `scripting` | Target penuh | Sebagian |
| 22 | Perbandingan harga/kupon | content script host toko, `storage` | Target penuh | Sebagian |
| 23 | Dompet kripto | content script MAIN, `storage`, popup | Sebagian (keamanan ditinjau khusus) | Sebagian |
| 24 | Editor/penampil PDF | `web_accessible_resources`, DNR redirect | Sebagian | Sebagian |
| 25 | Pembaca RSS | `alarms`, `storage`, badge | Target penuh | Target penuh |
| 26 | Manajer bookmark | `bookmarks` | Target penuh | Target penuh (host Ompong) |
| 27 | Pembersih riwayat/data | `history`, `browsingData` | Target penuh | Sebagian |
| 28 | Pengisi formulir | content script, `storage` | Target penuh | Sebagian |
| 29 | Pencari gambar terbalik | `contextMenus`, `tabs` | Target penuh | Sebagian |
| 30 | Ekspansi teks | content script editable | Target penuh | Sebagian |
| 31 | Pomodoro/fokus | `alarms`, `notifications`, DNR blokir situs | Target penuh | Sebagian |
| 32 | Cuaca/berita | popup, `alarms`, badge | Target penuh | Target penuh |
| 33 | Peningkat media sosial | content script host tertentu | Target penuh | Sebagian |
| 34 | Manajer unduhan | `downloads`, `downloads.open` | Target penuh | Sebagian |
| 35 | Arsip web/simpan halaman | `pageCapture`, `downloads` | Sebagian | Gagal jujur |
| 36 | Sitasi/bibliografi | content script, clipboard | Target penuh | Sebagian |
| 37 | Kamus definisi | content script, `contextMenus` | Target penuh | Sebagian |
| 38 | Pemilih warna/font finder | content script, `scripting`, `activeTab` | Target penuh | Sebagian |
| 39 | Audit SEO | content script, `tabs` | Target penuh | Sebagian |
| 40 | Audit aksesibilitas | `scripting`, content script | Target penuh | Sebagian |
| 41 | Penguji API/REST client | halaman ekstensi, host permission | Target penuh | Target penuh |
| 42 | Editor Markdown | halaman ekstensi, `storage`, clipboard | Target penuh | Target penuh |
| 43 | Papan tulis/whiteboard | halaman ekstensi, `storage` | Target penuh | Target penuh |
| 44 | Pengendali musik/media | content script, `tabs`, shortcut | Target penuh | Sebagian |
| 45 | Asisten AI | content script, `sidePanel`, host luas | Target penuh | Sebagian |
| 46 | Pemblokir pelacak privasi | DNR, `cookies`, badge | Target penuh | Sebagian |
| 47 | Manajer userscript | `scripting`, `userScripts`, host luas | Sebagian | Sebagian/gagal |
| 48 | Manajer gaya (userstyles) | content script CSS, `scripting` | Target penuh | Sebagian |
| 49 | Picture-in-picture video | content script, `scripting`, `activeTab` | Target penuh | Sebagian |
| 50 | Speed dial/halaman tab baru | `chrome_url_overrides` newtab, `topSites` | Sebagian | Sebagian |

Catatan: kategori 2, 11, 20, 35 menunjukkan batas nyata shell
WebView; di UI, ekstensi seperti itu diberi label kompatibilitas
sebelum instal, bukan dibiarkan rusak setelah terpasang.


## 10. API core yang diimplementasikan pelaksana (Linux dulu)

Urutan implementasi yang disarankan: (1) `ompong-core` tabs +
governor + policy dengan tesnya; (2) `ompong-ext` CRX3 + zip guard +
manifest + izin + match pattern dengan fixture kunci uji; (3) router
+ registry + DNR; (4) shell Linux tipis (jendela, tab strip virtual,
satu engine) yang mengeksekusi aksi core; (5) harness benchmark +
matriks ekstensi. Shell lain mengikuti trait yang sama.

```rust
// ---------- ompong-core: tab & governor ----------
pub struct TabId(pub u64);
pub struct ProfileId(pub u64);
pub enum TabState { Loading, Active, Warm, Frozen, Discarded, Crashed }
pub struct TabSnapshot {
    pub id: TabId, pub state: TabState, pub ram_bytes: u64,
    pub last_seen_ms: u64, pub pinned: bool, pub audible: bool,
    pub downloading: bool, pub dirty_form: bool,
    pub webrtc_active: bool, pub devtools_open: bool,
    pub modal_pending: bool, pub private_mode: bool,
}
pub fn governor_decide(input: &GovernorInput) -> Vec<GovernorAction>;

// ---------- ompong-core: kebijakan jaringan ----------
pub fn policy_decide(ctx: &RequestCtx, policy: &Policy) -> Decision;
pub fn redact_for_log(input: &str) -> String;

// ---------- ompong-ext: CRX3 & arsip ----------
pub struct ExtensionId(pub String);            // 32 char a-p
pub fn verify_crx3(bytes: &[u8], crypto: &dyn SignatureVerifier,
                   expected: Option<&ExtensionId>)
    -> Result<VerifiedCrx, CrxError>;          // §6.2
pub fn inspect_zip(entries: &[ZipEntryMeta], limits: &ZipLimits)
    -> Result<ZipPlan, ZipError>;              // §6.3, tanpa menulis disk

// ---------- ompong-ext: manifest & izin ----------
pub struct Manifest { /* hasil normalisasi MV2/MV3 §6.4 */ }
pub fn parse_manifest(json: &[u8]) -> Result<Manifest, ManifestError>;
pub enum Permission { /* satu varian per baris katalog §6.5 */ }
pub struct MatchPattern { /* scheme, host, path */ }
impl MatchPattern {
    pub fn parse(s: &str) -> Result<Self, PatternError>;
    pub fn matches(&self, url: &Url) -> bool;
}
pub struct PermissionDiff { pub added: Vec<Permission>,
    pub added_hosts: Vec<MatchPattern>, pub removed: Vec<Permission> }
pub fn diff_permissions(old: &Manifest, new: &Manifest) -> PermissionDiff;
pub fn compare_versions(a: &str, b: &str) -> Ordering;   // anti-downgrade

// ---------- ompong-ext: router chrome.* ----------
pub struct CallerCtx { pub ext: ExtensionId, pub kind: ContextKind,
    pub tab: Option<TabId>, pub private_mode: bool }
pub enum ContextKind { ServiceWorker, BackgroundPage, Popup, Options,
    ContentScript, DevTools, SidePanel }
pub fn route_call(registry: &Registry, caller: &CallerCtx,
                  api: &str, args: &serde_json::Value)
    -> Result<RoutedCall, RouteError>;
// RoutedCall = { izin lolos, target host/shell, args tersensor
//                sesuai izin (mis. tabs tanpa izin "tabs") }

// ---------- ompong-ext: DNR ----------
pub struct DnrEngine { /* indeks aturan statis+dinamis+sesi */ }
impl DnrEngine {
    pub fn load(&mut self, ext: &ExtensionId,
                rules: Vec<DnrRule>) -> Result<(), DnrError>;
    pub fn evaluate(&self, req: &RequestCtx) -> DnrOutcome;
}

// ---------- ompong-ext: registry instal ----------
pub enum InstallState { Requested, Downloading, Verifying,
    AwaitingConsent, Staging, Committing, Enabled, Disabled,
    Failed(InstallError) }
pub struct Registry { /* per ProfileId: ekstensi, izin diberikan,
                         pin, opt-in privat, akses file, versi */ }
impl Registry {
    pub fn begin_install(&mut self, profile: ProfileId,
        source: InstallSource) -> InstallId;
    pub fn apply_update_check(&mut self, ext: &ExtensionId,
        candidate: &Manifest) -> UpdateDecision;
    // UpdateDecision::{RejectDowngrade, NeedsConsent(PermissionDiff),
    //                  Activate, NoUpdate}
}
```

Kontrak yang tidak boleh dilanggar implementasi:

- Core tidak melakukan I/O; semua efek samping adalah nilai balik
  (aksi) yang dieksekusi shell, lalu hasilnya dilaporkan balik
  sebagai event. Ini yang membuat tes §8 mungkin.
- Setiap penolakan keamanan adalah error bertipe dengan alasan yang
  bisa ditampilkan ke user dalam Bahasa Indonesia.
- Tidak ada `unwrap`/`panic` pada jalur data dari luar (CRX, ZIP,
  manifest, aturan DNR, pesan ekstensi); fuzz membuktikannya.
- Versi skema state dan format registry dicatat sejak hari pertama.

## 11. Risiko dan keputusan yang masih terbuka

1. **Gerbang adapter CEF Linux/macOS dan Android** menunggu benchmark
   RAM/disk/kecepatan melawan Madify dan Chrome di mesin yang sama,
   plus hasil matriks 50 kategori dan bukti kecepatan tambalan mesin.
   Adapter dipilih demi ekstensi; lulus/tidaknya adalah data, bukan klaim.
2. **Kebijakan MV2**: Chrome sudah mematikan MV2; mendukung
   `webRequestBlocking` penuh berarti memelihara jalur lama.
   Rancangan: MV2 diterima dengan peringatan, blocking hanya di
   shell yang mampu, dan kategori 2 matriks mengukur biayanya.
3. **Layanan update CWS** dapat berubah/dibatasi Google untuk
   browser non-Chrome; jalur berkas `.crx` dan unpacked adalah
   cadangan yang selalu bekerja. UI tidak menjanjikan CWS selamanya.
4. **iOS tanpa ekstensi Chrome apa adanya** adalah batas platform;
   konverter subset Safari Web Extension adalah jalur jujurnya. Android
   mengejar ekstensi lewat adapter Chromium/GeckoView hasil spike.
5. **Sinkronisasi antarperangkat** di luar cakupan; bila diminta,
   wajib end-to-end terenkripsi dan dirancang terpisah.
