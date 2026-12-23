# Changelog

## Unreleased

- Test packages 0.1.0 for all OS: Windows x64 exe (598,528 B, Wine smoke
  home screen proven, real Windows/WebView2 still to prove), Linux x64
  shell tar.gz (E2E 54/54), Android debug APK (unit tests + signing
  verified, emulator blocked without KVM), macOS .app structure with
  labelled placeholder executable, iOS SwiftUI + Safari extension subset
  project. Hashes and proof limits in `docs/bukti-fungsi.md`.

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
