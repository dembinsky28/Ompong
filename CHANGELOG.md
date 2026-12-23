# Changelog

## Unreleased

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
- No installable browser yet; no performance or ad-blocking claims until
  benchmarked and tested on real sites.
