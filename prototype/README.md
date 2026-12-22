# Ompong Browser — Prototype Shell

Prototype shell browser fungsional (bukan mockup statis): tab pill, toolbar,
address pill, bookmark bar, panel Ompong Shield, popup ekstensi, dan memory
pill, mengikuti desain gelap `design/mockups/v2.html`. Halaman dibuka di
iframe per tab; tab nonaktif ditidurkan lalu dibuang oleh governor.

## Cara jalan

```sh
node prototype/server.mjs        # port default 8931
node prototype/server.mjs 9000   # port lain
```

Lalu buka <http://127.0.0.1:8931/>. Server hanya bind `127.0.0.1` dan tidak
memakai dependensi npm.

Validasi ekstensi, governor core, dan selektor Shield diteruskan ke biner
Rust `target/debug/ompong-tools` (subcommand `validate-extension`,
`governor`, `selectors`; stdin JSON, stdout JSON). Bila biner belum
dibangun, endpoint terkait membalas `503` JSON dan shell tetap jalan.

## Isi

- `index.html` — UI shell (tab, toolbar, address pill, bookmark bar, panel
  Shield, popup ekstensi, memory pill).
- `app.js` — state tab + API `window.Ompong` (`newTab`, `closeTab`,
  `activateTab`, `navigate`, `back`, `forward`, `reload`, `addBookmark`,
  `togglePrivate`, `setShieldEnabled`, `installExtension`,
  `openShieldPanel`, `setSetting`, `getState`). Bookmark, riwayat, dan
  settings tersimpan di `localStorage`; riwayat tab privat tidak dicatat.
  Governor berjalan tiap 500 ms: tab nonaktif melewati `window.__governorMs`
  (default 30000) menjadi *Tidur*, melewati 3× menjadi *Dibuang* dan dimuat
  ulang saat diklik.
- `server.mjs` — server statis + halaman uji + API.
- `extension-example/` — ekstensi contoh MV3 "Ompong Contoh"
  (`manifest.json`, `content.js`, `popup.html`).

## Endpoint server

| Endpoint | Isi |
|---|---|
| `GET /`, `GET /app.js` | shell prototype |
| `GET /extension-example/*` | berkas ekstensi contoh |
| `GET /site/home`, `GET /site/page2` | situs uji bertautan |
| `GET /files/ompong-test.txt` | berkas unduhan uji |
| `GET /video` | fixture mirip YouTube (slot/overlay/script iklan) |
| `GET /music` | fixture mirip Spotify (slot iklan) |
| `GET /api/stats` | JSON hitungan hit per path |
| `POST /api/validate-extension` | `{manifestText}` → ompong-tools |
| `POST /api/governor` | `{tabs, activeId, now, config}` → ompong-tools |
| `GET /api/shield-selectors?host=youtube.com` | selektor Shield → ompong-tools |
