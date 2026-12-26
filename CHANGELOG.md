# Changelog

All notable changes to Savewell are documented here. This project follows [Semantic Versioning](https://semver.org/).

## [0.3.0] - 2026-12-26

### Added
- **Interactive "Save Profile from Found Fields" (Desktop UI):** Turn pinned or compared fields inside **Field Finder** into a permanent, reusable data-only TOML game profile in one click — Overview refreshes immediately with zero coding required.
- **One-Command AI Editor Auto-Connect (`savewell-cli connect --auto` & Desktop UI):** Safely detects and wires Cursor, Claude Code, Claude Desktop (including Windows MSIX / `Claude-Data`), Antigravity, and Windsurf with symlink-checked atomic JSON merging, plus `--profile compact` (6 daily tools) and `--dry-run`.
- **MCP Tool Annotations & Compact Profile:** Added standard MCP annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`) and `When to call:` / `Returns:` guidance across all 14 tools, plus `--profile compact` (`SAVEWELL_MCP_PROFILE=compact`).
- **Claude Code Plugin Marketplace & Directory Docs:** Added `.claude-plugin/marketplace.json`, `plugins/savewell/`, `docs/mcp-directory-listing.md`, and `profiles/README.md` (15-line community TOML contribution guide).
- **Packaging & Visual Proof:** Added Scoop, Homebrew Cask, and Winget manifest templates under `packaging/`, plus synthetic Light & Dark screenshots and honest comparison table in `README.md`.

### Fixed
- **File Explorer Default Filter:** Defaulted `Open file` to `All Files (*.*)` first (with SQLite & Common Save filters below) so `.db`, `.sqlite`, `.db3`, `.s3db`, `.gvas`, and extensionless saves are immediately selectable; expanded `Add folder` scan depth to 4.
- **macOS Release CI Runner:** Updated macOS Apple Silicon release runner from retired `macos-14` to `macos-15` so Windows, macOS (`arm64` + `x64`), and Linux releases all pass green.
- **Repository Branding:** Updated all URLs, badges, and packaging scripts to `https://github.com/Ahmed-Asif1/Savewell`.

## [0.2.0] - 2026-12-26

### Added
- **Unreal Engine GVAS (`.sav`) Codec:** Pure-Rust `uesave` integration supporting Palworld, Deep Rock Galactic, Manor Lords, Lies of P, Sifu, and Grounded — plus automatic discovery of `Saved/SaveGames` folders.
- **SQLite 3 (`.db`, `.sqlite`, `.sav`) Codec:** Bundled `rusqlite` support (gated behind `os` so pure core remains WASM-ready) with table/row browsing and schema-validated parameterized `UPDATE` writes for Civ VI, Hogwarts Legacy, and SQLite indie saves.
- **CK3 Deep Player Ruler & EU4 Monarch Powers:** Extracts CK3 `currently_played_characters` → `living` → `alive_data` (`gold`, `prestige`, `piety`, `stress`, `dread`) and EU4 `powers={ adm dip mil }` (`adm_power`, `dip_power`, `mil_power`) with surgical in-place patching.
- **Runtime Data-Driven TOML Profile Engine (`profiles/*.toml`):** Loads 5 curated built-in profiles (`europa-universalis-iv`, `crusader-kings-iii`, `stardew-valley`, `mad-games-tycoon-2`, `disco-elysium`) plus any user-added `*.toml` profile dropped into `profiles/` with plain-English labels, descriptions, and automatic running-game guards.
- **Header-Sniffed Discovery:** Fast 64-byte magic check filters out unsupported proprietary encrypted `.dat` files (such as `Share.dat`) from auto-discovery while keeping manual Open File available.
- **Cross-OS CI & Release Fix:** Fixed macOS clippy warning (`.next_back()`) and updated macOS x64 release runner to `macos-15-intel`.

## [0.1.2] - 2026-12-26

### Added & Improved
- **Deep Paradox Player Extraction & Surgical Editing:** EU4 (`countries -> TAG`), Victoria II (multi-line `TAG=\n{`), and Stellaris (`country -> 0` + `standard_economy_module -> resources`) now automatically surface the active player's real `treasury`, `manpower`, `sailors`, `prestige`, `stability`, `legitimacy`, `research_points`, `leadership`, `energy`, `minerals`, and `alloys` deep inside 20–130 MB saves and surgically edit only the targeted line.
- **Comment-Preserving INI / CFG / `.properties` Patching:** Editing Unreal `GameUserSettings.ini`, Bethesda INIs, or Godot `ConfigFile` saves now patches lines in place while preserving every `#` and `;` comment and key order.
- **Upgraded MCP Server (13 Tools + Resources + Prompts):** Added `list_children`, `create_snapshot`, `apply_recipe`, and `list_approved_folders`, enriched `inspect_save` with `smart` categorized summaries for every non-profiled game, added `resources/list` + `resources/read` and `prompts/list` + `prompts/get`, and added actionable folder-approval remediation hints on access denials.
- **13-Game End-to-End Test Corpus:** Added automated round-trip integration tests covering EU4, Victoria II, Stellaris, Stardew Valley XML, RimWorld XML, RPG Maker MV/MZ LZ-String, Minecraft GZIP-NBT, Unity ES3 (Mad Games Tycoon 2), Disco Elysium ZIP-JSON, comment-preserving INI, YAML, Valve VDF, and Apple Binary/XML Plist.
- **Topbar Responsiveness:** Fixed segmented tab clipping on narrower windows.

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
