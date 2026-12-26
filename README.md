# Savewell

**Calm, surgical, byte-exact local save editor for offline single-player games — built for both humans and AI coding assistants.**

[![CI](https://github.com/Ahmed-Asif1/Savewell/actions/workflows/ci.yml/badge.svg)](https://github.com/Ahmed-Asif1/Savewell/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/Ahmed-Asif1/Savewell?color=0066dc)](https://github.com/Ahmed-Asif1/Savewell/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-555.svg)](https://github.com/Ahmed-Asif1/Savewell/releases)

Savewell opens **26 common save & database formats** — including **Unreal Engine GVAS (`.sav`)**, **SQLite 3 (`.db` / `.sqlite`)**, **HTML5 / itch.io web saves (Twine/SugarCube, Construct LZ-String, URL-encoded JSON)**, **Paradox Clausewitz (EU4, CK3, Stellaris, Victoria II)**, **Unity ES3**, **XML (Stardew Valley, RimWorld)**, **Minecraft NBT**, **RPG Maker**, **JSON/GZIP/ZIP**, **TOML**, and **INI** — edits **only the exact values you change**, keeps **64-bit IDs untouched**, and saves verified backups **outside your game's save folder** so your in-game Load menu stays spotless.

<p align="center">
  <img src="docs/screenshots/savewell-light.png" alt="Savewell Light Mode — Overview with grouped Apple-style rows" width="49%" />
  <img src="docs/screenshots/savewell-dark.png" alt="Savewell Dark Mode — Staged edits and Review & Save bar" width="49%" />
</p>

---

## Quick Start (< 60 Seconds)

### Desktop App (Windows, macOS, Linux)

1. Head to **[Latest Release](https://github.com/Ahmed-Asif1/Savewell/releases/latest)** and download the archive for your OS:
   - **Windows:** `Savewell-v*-windows-x64.zip` → extract → double-click **`Savewell.exe`**
   - **macOS (Apple Silicon / Intel):** `Savewell-v*-macos-arm64.tar.gz` or `macos-x64.tar.gz` → extract → run `Savewell`
   - **Linux / Steam Deck:** `Savewell-v*-linux-x64.tar.gz` → extract → run `./Savewell`
2. Pick any auto-detected game on the left, click **Open file**, or drag-and-drop any save (`.sav`, `.save`, `.db`, `.sqlite`, `.eu4`, `.ck3`, `.xml`, `.json`, extensionless saves) straight onto the window.
3. Adjust values, click **Review and save** to inspect the exact before/after diff, and save with automatic external backup + 1-click **History** rollback.

> **First-launch note on unsigned open-source builds:**
> Savewell is 100% open-source and currently distributed without a paid code-signing certificate.
> - **Windows SmartScreen:** Click **More info → Run anyway**, and optionally verify the SHA-256 hash against `SHA256SUMS.txt` on the release page.
> - **macOS Gatekeeper:** Right-click the app → **Open**, or run `xattr -dr com.apple.quarantine ./Savewell`.

### Package Managers (Templates Ready)

Manifests are included in [`packaging/`](packaging/):
- **Scoop (Windows):** [`packaging/scoop/savewell.json`](packaging/scoop/savewell.json)
- **Winget (Windows):** [`packaging/winget/AhmedAsif1.Savewell.yaml`](packaging/winget/AhmedAsif1.Savewell.yaml)
- **Homebrew Cask (macOS):** [`packaging/homebrew/savewell.rb`](packaging/homebrew/savewell.rb)

---

## Use With AI Assistants (14-Tool MCP Server + Auto-Connect)

Don't want to hunt through a 40 MB save file by hand? Savewell ships a hardened **local stdio MCP server** (`savewell-cli mcp`) backed by the exact same Rust safety engine.

### One-Command Auto-Connect

```bash
# Auto-detect and safely wire Cursor, Claude Code, Claude Desktop, Antigravity, and Windsurf
savewell-cli connect --auto

# Preview without writing
savewell-cli connect --auto --dry-run

# Or connect one editor in compact 6-tool mode
savewell-cli connect --client cursor --profile compact
```

You can also click **Use with an AI assistant → Auto-connect editors** inside the desktop app.

### Claude Code Plugin Marketplace

```bash
claude plugin marketplace add Ahmed-Asif1/Savewell
claude plugin install savewell@savewell
```

### Safety Contract for AI Agents

- **Approved folders only:** Agents can only touch folders you explicitly approve (`savewell-cli approve-folder <dir>`), with canonicalized path-traversal protection.
- **Two-phase writes:** Every write requires `preview_patch` (producing a deterministic `preview_id`) → human approval → `apply_patch(preview_id)`. Refuses if the file changed or the game is running.
- **Complete MCP annotations:** Every tool declares `readOnlyHint`, `destructiveHint`, `idempotentHint`, and `openWorldHint`, plus **Full (14 tools)** and **Compact (6 daily tools)** profiles.
- **Agent-craftable profiles (`save_profile`):** Ask your AI assistant to inspect any new game and save a reusable TOML profile in one step.

See [`docs/mcp-directory-listing.md`](docs/mcp-directory-listing.md) for manual Cursor, Claude Desktop, Windsurf, Antigravity, and Smithery configs.

---

## Honest Comparison

| Capability | Savewell | Single-Game Editors | Raw JSON / Hex Editors | Live Memory Tools (Cheat Engine) |
| --- | --- | --- | --- | --- |
| **Works across 24 formats (Unreal, SQLite, Paradox, Unity, XML, NBT, JSON, INI)** | Yes (zero-profile Smart Analyzer + TOML profiles) | 1 game only | Manual decoding | Per-game tables |
| **Surgical byte-exact edits (untouched bytes & 64-bit IDs preserved)** | Yes (tested byte-for-byte) | Varies | Easy to corrupt or round `int64` | N/A (RAM only) |
| **External verified backups + 1-click rollback** | Yes (`%LocalAppData%\Savewell\backups\`) | Rarely | Manual | No |
| **Interactive Field Finder ("Compare two saves") + Save as Profile** | Yes (GUI, CLI, and MCP) | No | Manual diff | Unknown-value scans |
| **Native AI Assistant MCP server with preview-before-write** | Yes (14 tools + `connect --auto`) | No | No | No |
| **Encrypted / proprietary anti-tamper binary saves** | Read-only / unsupported (honestly filtered) | Sometimes | Reverse-engineering required | Works in RAM |

---

## Supported Formats (26)

| Category | Formats | Example Games |
| --- | --- | --- |
| **Unreal Engine** | GVAS (`.sav`, pure-Rust `uesave`) | Palworld, Deep Rock Galactic, Manor Lords, Lies of P, Sifu, Grounded |
| **Databases** | SQLite 3 (`.db`, `.sqlite`, `.sqlite3`, `.db3`, `.s3db`) | Civilization VI, Hogwarts Legacy, SQLite indie games |
| **HTML5 / Web / itch.io** | LZ-String Base64 (multi-line safe), LZ-String URI Component, URL-Encoded JSON, NW.js/Electron & itch.io auto-discovery | Twine / SugarCube (`.save`), Construct 2/3, RPG Maker MV/MZ web & NW.js builds, idle/incremental itch.io games |
| **Paradox Grand Strategy** | Clausewitz & ZIP-Clausewitz (`.eu4`, `.ck3`, `.v2`, `.sav`, `.hoi4`, `.v3`) | Europa Universalis IV (treasury, manpower, ADM/DIP/MIL powers), Crusader Kings III (player ruler gold/prestige/piety/stress), Stellaris, Victoria II |
| **JSON Family** | Raw JSON, GZIP-JSON, Zlib-JSON, Zstd-JSON, ZIP-JSON, Base64-JSON, Base64-GZIP-JSON, UTF-16LE JSON, Unity Easy Save 3 (`NaN`/`Infinity` safe + wrapper unwrapping) | Ascension Sandbox, Disco Elysium, Mad Games Tycoon 2, Cult of the Lamb, Hades / indie Unity & Godot games |
| **XML** | Surgical XML & GZIP-XML | Stardew Valley, RimWorld, Unity Linux PlayerPrefs |
| **Voxel / RPG / Engine** | Minecraft NBT & GZIP-NBT (`.dat`), RPG Maker MV/MZ LZ-String (`.rpgsave`/`.rmmzsave`), Apple Binary & XML Plist, Valve VDF/ACF, YAML 1.2, TOML, comment-preserving INI / CFG / `.properties` | Minecraft, RPG Maker MV/MZ, macOS Unity PlayerPrefs, Steam configs, Unreal/Bethesda/Godot INIs |

---

## Add Your Favorite Game in 15 Lines (No Rust Required)

Savewell works automatically without profiles, and you can turn discovered fields into a permanent game profile in two ways:
1. **In the desktop app:** Open **Field Finder** → **Pick earlier save** → pin the matching fields → click **Save profile**.
2. **Share with the community:** Drop a 15-line data-only TOML file into [`profiles/`](profiles/) and open a PR — see [`profiles/README.md`](profiles/README.md).

---

## Build From Source

Requires **Rust (stable)** and **Node.js 20+**:

```bash
# 1. Build the React + TypeScript UI
npm --prefix ui ci
npm --prefix ui run build

# 2. Verify formatting, pure WASM-ready core, Clippy, and all tests
cargo fmt --all -- --check
cargo check -p savewell-core --no-default-features
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 3. Build standalone release binaries (embeds ui/dist via custom-protocol)
cargo build --release -p savewell-cli -p savewell-desktop
```

---

## Security & Safety Invariants

- **Offline single-player saves only** — Savewell never touches online/multiplayer servers or game binaries.
- **External backups only** — Backups live in `%LocalAppData%\Savewell\backups\` (Windows), `~/Library/Application Support/Savewell/backups/` (macOS), or `~/.local/share/Savewell/backups/` (Linux).
- **256 MB decompression-bomb cap**, **schema-validated parameterized SQLite updates**, **symlink-checked atomic MCP config merging**, and **strict local-only Tauri CSP**.
- See [`SECURITY.md`](SECURITY.md) for vulnerability reporting and [`CONTRIBUTING.md`](CONTRIBUTING.md) to contribute.

## License

[MIT](LICENSE)
