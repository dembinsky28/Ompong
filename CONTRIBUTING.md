# Contributing to Ompong Browser

Thank you for helping. Ompong's rules are simple and strict:

1. **No unmeasured claims.** Performance, RAM, privacy, and extension
   compatibility claims need benchmark or test evidence in the pull request.
2. **Honest platform limits.** iOS cannot run Chrome extensions; Android
   WebView cannot either. Do not paper over platform limits in UI text.
3. **Original work.** Do not copy another browser's assets, text, or code
   unless its license allows it and attribution is included.
4. **Core stays pure.** `crates/ompong-core` has no OS or engine dependencies;
   platform code lives in `platform/` shells.
5. **Tests first for logic.** Tab governor, manifest/permissions, and policy
   changes need unit tests.

Run before opening a pull request:

```bash
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Open an issue first for anything larger than a small fix so the approach can
be agreed before code is written.
