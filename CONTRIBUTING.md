# Contributing to Savewell

Thank you for helping make Savewell calmer, safer, and more useful for players and coding agents!

## What Makes a Great Contribution?

1. **New Game Profiles (`profiles/*.toml`):** Data-only TOML files describing save locations, supported versions, plain-English field labels, valid ranges, and running process names.
2. **Shareable Recipes (`recipes/*.toml`):** Small, balanced, human-readable edit presets (like `recipes/gentle-early-boost.toml`).
3. **New Format Codecs (`crates/savewell-core/src/format/`):** Clean-room decoders/encoders for additional offline single-player save formats, preserving untouched bytes wherever possible.
4. **UI & Accessibility Polish:** Clearer plain-English copy, keyboard accessibility, and smooth animations without clutter.

## Hard Rules (Please Follow)

- **No proprietary files:** Never commit copyrighted game binaries, DLLs, art assets, decompiled source code, or personal save files. All tests must use small synthetic fixtures.
- **Offline single-player only:** Do not submit profiles, bypasses, or tools targeting online or multiplayer games.
- **Preserve safety invariants:** Every write must go through `preview` → `apply`, verify backups outside game folders, protect >53-bit integers as strings, and bound decompressed input size.

## Adding a Game Profile

1. Copy [`profiles/ascension-sandbox.toml`](profiles/ascension-sandbox.toml) to `profiles/<game-id>.toml`.
2. Fill in `save_paths`, `detection`, `supported_versions`, `process_names`, `defaults`, and `enums`.
3. Test it against a copy of a save file (never a live playthrough).

## Running Quality Checks Locally

Before opening a pull request, make sure every gate passes:

```bash
npm --prefix ui run build
cargo fmt --all -- --check
cargo check -p savewell-core --no-default-features
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Or simply run `just check`.
