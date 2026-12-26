# Changelog

All notable changes to Savewell are documented here. This project follows [Semantic Versioning](https://semver.org/).

## [0.1.1] - 2026-12-26

### Changed
- **Cupertino Neutral + Sapphire Blue Palette:** Replaced the mint-green palette with pure neutral alabaster (Light) and obsidian graphite (Dark) surfaces paired with authoritative Sapphire Blue (`#0066dc` / `#4d94ff`) and matching app icons, zero glassmorphism.
- **Apple System Settings Overview (Zero Card Spam):** Replaced repetitive card boxes with calm grouped horizontal rows, hover-revealed quick-adjust tools (`+10%`, `×2`), native Apple spring toggle switches, and direct section jump links.
- **2-Pane Section Navigator (`All fields`):** Added a sticky searchable left rail of save sections alongside the field inspector with type filters (`All`, `Numbers`, `Text`, `Toggles`), breadcrumbs, and 1-click Copy JSON.
- **Smarter Detection:** Filtered internal engine array-length counters (`Anz_*`, `*_count`, `*_len`, hashes), unwrapped Unity ES3 array wrappers directly, surfaced real game names in the top bar, and extracted Unity ES3 global studio name / funds / year cleanly.
- **Game Library Home & `Ctrl+K` Command Palette:** Added a multi-game Library dashboard and Spotlight-style `Ctrl+K` Command Palette for instant jumps and actions.

## [0.1.0] - 2026-12-26

### Added
- **Rust Core Engine (`savewell-core`):**
  - Zero-copy surgical byte-span JSON patcher preserving untouched bytes, 64-bit integers, float formatting, and escape sequences.
  - Lazy DOM loading for fast opens on large saves (58 MB+ files open in under a second).
  - Two-phase guarded writes (`preview_id` + stale-file detection + running-game detection via `sysinfo` + BLAKE3-verified external backups + atomic `tempfile` write with read-back verification).
  - Broad format support (22 formats): GZIP-JSON, Zlib-JSON, Zstd-JSON, Raw JSON, Unity Easy Save 3 JSON (`NaN`/`Infinity` safe + automatic `{"__type", "value"}` unwrapping), RPG Maker MV/MZ LZ-String (`.rpgsave`/`.rmmzsave`), Base64-JSON, Base64-GZIP-JSON, UTF-16LE JSON, ZIP-JSON, surgical XML & GZIP-XML (`roxmltree` for Stardew Valley, RimWorld, Unity Linux PlayerPrefs), YAML 1.2, Valve KeyValues/VDF, Apple Property Lists (XML & Binary `.plist`), Minecraft/Voxel NBT & GZIP-NBT, nested Paradox Clausewitz & ZIP-Clausewitz (CK3, EU4, HOI4, Stellaris, Victoria II & 3), TOML, and INI/CFG/Properties.
  - Deep recursive **Smart Save Analyzer** (categorizes Resources, Stats, Progress, Identity, and Settings across any game), one-click Quick Adjust (`+10%`, `+50%`, `×2`), per-game Field Pinning, and guided **Field Finder** (2-save stat isolator with Increased/Decreased filters + inline editing).
  - Cross-platform auto-discovery across Windows (`%AppData%`, `%LocalAppData%`, `LocalLow`, `Documents`, `Saved Games`), macOS (`Library/Application Support`, `Library/Preferences`, `Documents`), and Linux / Steam Deck (`~/.local/share`, `~/.config/unity3d`, Proton `compatdata`).
  - **Compare Two Saves** diff engine and data-only **TOML Recipe** support.
  - WASM-ready core (`--no-default-features` compiles cleanly without OS dependencies).
- **Desktop App (`Savewell.exe`, Tauri v2 + React + TypeScript):**
  - Calm, jargon-free Porcelain Mist + Alpine Jade design in Light and Dark modes with native titlebar theme sync.
  - Multi-game auto-discovery sidebar, custom folder picker, drag-and-drop file opening, Quick Recipes, TOML recipe import, manual "Snapshot now" backups, one-click restore, and keyboard shortcuts (`Ctrl+K`, `Ctrl+S`, `Esc`, `?`).
  - Built-in live MCP server health check and one-click assistant setup copy.
- **CLI & MCP Server (`savewell-cli.exe`):**
  - Full CLI (`discover`, `inspect`, `get`, `search`, `compare`, `patch`, `backups`, `restore`, `approve-folder`, `export`, `mcp`) with `--json` output.
  - Hardened JSON-RPC 2.0 MCP stdio server exposing 9 safe tools with approved-folder sandboxing, path-traversal protection, 64-bit integer string safety, and untrusted-data framing.
- **Security Hardening & Portable Distribution:**
  - Locked-down local-only CSP, 256 MB decompression-bomb cap, sibling-only CLI execution, and clean portable Windows release packaging with SHA-256 checksums.
