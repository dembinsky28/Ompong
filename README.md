<p align="center"><img src="assets/brand/ompong-app-icon.svg" width="128" alt="Ompong Browser icon"></p>

<h1 align="center">Ompong Browser</h1>

<p align="center"><b>Light on RAM. Closed to trackers.</b></p>

<p align="center">
  <a href="README.id.md">Bahasa Indonesia</a> ·
  <a href="docs/PRD.md">Design document</a> ·
  <a href="docs/arsitektur-performa-jaringan.md">Architecture</a> ·
  <a href="benchmarks/README.md">Benchmark plan</a>
</p>

[Home mockup](design/mockups/v2.html) · [Shield panel](design/mockups/v2.html)

**Ompong** is a small browser being built for people with many tabs and
modest hardware. The goal: background tabs sleep and are then discarded
from RAM, ads and trackers are blocked from the start, extensions install
with their full permissions shown in plain language, and there is no
required account and no Ompong telemetry. What exists today is stated
per OS below — several of those goals are not proven yet.

> **Status: 0.1.0 test packages for Windows/Linux/Android; macOS/iOS
> foundations only. Not a final release.** A tested platform-independent
> Rust core, a Linux shell over a system Chromium engine, a native Windows
> WebView2 shell, and an Android WebView app exist as test packages
> (honest per-OS status: `dist/README-uji.txt`, proof:
> [docs/bukti-fungsi.md](docs/bukti-fungsi.md)). Windows and Android have
> no runtime proof on real devices yet, macOS/iOS have not been compiled,
> and no performance claim is made until the benchmark in
> [benchmarks/](benchmarks/README.md) proves it against Madify, Edge, Brave,
> and Firefox on the same machine.

## Engine adapters and honest platform limits

One shared Rust core, one engine adapter per OS, chosen for extension
support first — not one engine forced everywhere:

| OS | What exists in 0.1.0 | Extensions, honestly |
|---|---|---|
| Windows | Native Rust shell + WebView2 host code (test zip; no real-Windows runtime proof yet) | WebView2 `AddBrowserExtension` host + permission dialog written and unit-tested, never yet executed successfully on Windows; no direct Chrome Web Store install (manual .crx), no toolbar icon/popup/badge yet |
| Linux | Rust shell driving a system Chromium via CDP (engine not bundled; no native window, no CEF) | Own unpacked MV3/MV2 subset only: content scripts, popup, badge, `chrome.storage.local`, `runtime.sendMessage`, `tabs.query`. No service worker, no Chrome Web Store; content scripts run in per-extension isolated worlds |
| macOS | Swift WKWebView foundation + labelled placeholder zip; not compiled (needs a Mac) | Content-script subset code only, uncompiled; no CEF, no Chrome extensions |
| Android | Java + system WebView app (debug-signed APK; no device runtime proof yet) | Chrome/Web Store extensions cannot run in system WebView; built-in Shield + userscripts only |
| iOS | SwiftUI/WKWebView foundation; no artifact, not compiled | Safari Web Extension subset code only; Chrome extensions cannot run as-is |

Trade-off, stated plainly: there is no CEF build and no direct Chrome Web
Store install on any OS today. "Super light" is a benchmark target, not a
promise, and no OS gets a "100% of extensions" claim before a
compatibility matrix on real devices proves it.

## Why it should be light

- Native shell; the web engine does not start before the first site.
- Tab governor: at most 8 live renderers in Saver mode, suspend after
  30 seconds, discard after 10 minutes, lazy session restore for 100–500 tabs.
- **Ompong Shield**, a Brave-Shields-style built-in blocker: original Rust
  filter engine (domain-indexed, declarative/native decisions), per-site
  panel with blocked counts, aggressive mode, third-party cookie,
  fingerprint, HTTPS-upgrade, script and social-embed controls. No
  per-request IPC to the host and no interval scripts. See
  [docs/ompong-shield.md](docs/ompong-shield.md) for honest limits —
  first-party/SSAI ads inside a stream cannot always be separated.
- No news feed, crypto, shopping, AI sidebar, or promotional background
  services. No built-in VPN; install a VPN extension if you want one.

## Privacy and security targets (design, not all implemented yet)

Tracking prevention Strict, site permissions denied by default, HTTPS-only
for public sites, DuckDuckGo search with online suggestions off, encrypted
local data, signed updates, and extension signature (CRX3) verification with
complete permission dialogs — including optional and unknown permissions.

## Repository layout

| Path | What it is |
|---|---|
| `crates/ompong-core/` | Tested platform-independent Rust core: tab governor, extension manifest/permissions, privacy/network policy, Ompong Shield filter engine |
| `assets/filters/` | Ompong Shield default filter list (own curation, starter list) |
| `platform/` | Per-OS shell plans and spike checklists (Windows, Linux, macOS, Android, iOS) |
| `docs/` | PRD, architecture, extension system, design spec, audit rubric |
| `design/mockups/` | Original HTML mockups and screenshots |
| `assets/brand/` | Logo SVG/PNG/ICO and brand sheet |
| `benchmarks/` | Fair benchmark plan and harness |

## Build and test the core

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security reports:
[SECURITY.md](SECURITY.md).

## Attribution

Ompong is developed from the concepts of **Madify** and **Brave Shields**,
stated openly so readers can compare it against its references:

- **Madify** — lightweight native Rust shell, sleeping/discarded background
  tabs, memory pill, and immersive dark appearance.
  Repositories: [madriztra/Madify](https://github.com/madriztra/Madify) and
  [madriztra/Madify-Source](https://github.com/madriztra/Madify-Source)
  (MIT license).
- **Brave Shields** — built-in per-site ad and tracker blocking, developed
  further here as Ompong Shield.
  Repositories: [brave/brave-browser](https://github.com/brave/brave-browser)
  and [brave/adblock-rust](https://github.com/brave/adblock-rust)
  (`adblock-rust` under MPL-2.0).

Ompong is **not** an official fork of Madify or Brave and is not affiliated
with or endorsed by either project or its authors. No Madify or Brave code,
assets, logos, or wallpapers have been copied; Ompong's engine and
implementation are original. All third-party names and marks are trademarks
of their respective owners, and third-party licenses will be respected and
credited if any such component is ever adopted. Full statement:
[docs/ATTRIBUTION.md](docs/ATTRIBUTION.md).

## License

MIT — see [LICENSE](LICENSE). The project owner may change this before the
first public release.
