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

**Ompong** is a small, fast browser being built for people with many tabs and
modest hardware: background tabs sleep and are then discarded from RAM, ads
and trackers are blocked from the start, Chrome Web Store extensions install
directly with their full permissions shown in plain language, and there is no
required account and no Ompong telemetry.

> **Status: 0.1.0 test packages for Windows/Linux/Android; macOS/iOS foundations. Not a final release.** Design, brand, a tested
> platform-independent Rust core, and a functional Chromium prototype shell
> exist; the E2E proof is in [docs/bukti-fungsi.md](docs/bukti-fungsi.md)
> (`./tests/e2e/run.sh`). There is no installable native browser yet,
> and no performance claim is made until the benchmark in
> [benchmarks/](benchmarks/README.md) proves it against Madify, Edge, Brave,
> and Firefox on the same machine.

## Engine adapters and honest platform limits

One shared Rust core, one engine adapter per OS, chosen for extension
support first — not one engine forced everywhere:

| OS | Engine adapter | Extensions, honestly |
|---|---|---|
| Windows | WebView2 (Chromium) + native Rust shell | Manifest V3 from the Chrome Web Store, with Ompong-built toolbar/popup/permissions UI |
| Linux | CEF Chrome-style / Chromium shell | Chrome extensions via the Chrome layer; compatibility proven per extension |
| macOS | CEF Chrome-style / Chromium shell | Chrome extensions via the Chrome layer; compatibility proven per extension |
| Android | Chromium-based or GeckoView (spike decides) | Target: installable WebExtensions/Chrome-style extensions; system WebView alone cannot do this |
| iOS | WKWebView (App Store requirement) + Safari Web Extension converter | Converted subset only; Chrome extensions cannot run as-is |

Trade-off, stated plainly: CEF/Chromium on Linux and macOS costs far more
disk (hundreds of MB installed) and RAM than a system webview, and Ompong
must ship engine security updates itself. That is the price of real Chrome
extensions there; the tab governor and native shell keep RAM in check, but
"super light" on those OSes is a benchmark target, not a promise. Spike
gates (installed size, idle/10-tab RAM, real extensions, update cadence)
decide whether each adapter ships. No OS gets a "100% of extensions" claim
before the compatibility matrix proves it.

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
