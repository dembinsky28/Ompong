# Changelog

## Unreleased

- Post-59/100 audit fixes: Linux extension content scripts now run in a
  CDP isolated world (page main world cannot see shim/token; E2E 73/73),
  honest benchmark vs plain Chromium on the same engine (Ompong Linux is
  currently heavier/slower; no Madify claim), real-site Shield evidence
  (YouTube 2/140, Spotify 1/115, Kompas 34/320, Detik 12/223 blocked;
  SSAI/first-party stream ads not proven gone), Windows visual fixes +
  31 unit tests, Android private DOM-storage cleanup + 44 unit tests.
  Packages rebuilt; hashes in `docs/bukti-fungsi.md`.

- Test packages 0.1.0 for all OS, post-audit fixes: Windows x64 exe
  (833,536 B, mockup-v2 home + WebView2 extension host with permission
  dialog, Wine smoke proven, real Windows/WebView2 still to prove),
  Linux x64 shell tar.gz (mockup-v2 home, E2E 70/70 incl. extension
  path-traversal/per-extension-token security regression, real HTTPS
  example.com proven), Android debug APK (36/36 unit tests, cleartext
  off, mixed content blocked, SSL hard-fail, private cookies cleared),
  macOS placeholder .app + XcodeGen project, iOS SwiftUI + Safari
  extension subset. Hashes and proof limits in `docs/bukti-fungsi.md`.

- Phase 2: native Windows shell crate (Win32 + WebView2, lazy engine start,
  tab governor suspend/discard, InPrivate, downloads, settings, Shield
  domain blocking) — cross-checked for Windows GNU/MSVC targets, not yet
  run on Windows. Original CRX3 signature verifier (RSA/ECDSA) and safe ZIP
  unpacker in core with tamper/traversal tests. Real uBlock Origin Lite MV3
  package unpacked and permission-audited locally; Chrome Web Store CRX
  endpoint returned 403 from the test network.

- Foundation: product design document, per-OS architecture, anti-lag network
  design, extension system design, brand identity (Celah Perisai), HTML
  mockups, and a tested platform-independent Rust core (tab governor,
  extension manifest/permissions, privacy/network policy).
- Ompong Shield: original Rust filter engine (safe EasyList/AdGuard subset,
  domain-indexed lookup, cosmetic rules, internal scriptlet registry,
  per-site settings and counters), starter default filter list, shield
  toolbar icon + panel mockup, and honest YouTube/Spotify limits with a
  real-site test matrix gate.
- Test packages exist; no performance or real-site ad-blocking claims until
  benchmarked and tested on real sites.
