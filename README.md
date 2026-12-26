# Savewell

**A calm, safe, cross-platform save editor for offline single-player games — built for both people and AI coding assistants.**

[![License: MIT](https://img.shields.io/badge/License-MIT-166a55.svg)](LICENSE)
[![CI](https://github.com/Ahmed-Asif1/Safewell/actions/workflows/ci.yml/badge.svg)](https://github.com/Ahmed-Asif1/Safewell/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/Ahmed-Asif1/Safewell?color=166a55)](https://github.com/Ahmed-Asif1/Safewell/releases/latest)

Editing a single-player save file shouldn't mean risking a 50-hour playthrough, staring at raw hex dumps, or fighting obfuscated memory scans. **Savewell** opens saves across **24 common game & config formats** on **Windows, macOS, and Linux / Steam Deck**, loads community TOML game profiles dynamically at runtime, surfaces the values you actually care about in plain English, previews every change side by side, backs up your untouched original automatically, and writes back cleanly.

Everything runs **100% locally on your machine** — no accounts, no cloud uploads, no telemetry, and no network calls.

---

## Download & Run (No Installer Clutter)

1. Head to the **[Latest Release](https://github.com/Ahmed-Asif1/Safewell/releases/latest)** page.
2. Download the archive for your OS (for Windows: **`Savewell-v0.1.0-windows-x64.zip`**, ~5 MB).
3. Extract the folder anywhere you like and double-click **`Savewell.exe`** (or `./Savewell` on macOS/Linux).

Inside the archive is a clean, unmistakable layout — no DLL maze, no buried binaries:

```text
Savewell/
├── Savewell.exe          ← Desktop app (double-click to open)
├── savewell-cli.exe      ← CLI & AI assistant (MCP) server
├── profiles/             ← Optional game profiles (TOML)
├── recipes/              ← Shareable preset edits (TOML)
├── README.txt            ← 1-minute quick start
└── LICENSE               ← MIT License
```

> **Optional Desktop & Start Menu shortcuts (Windows):** Building from source? Run `powershell -ExecutionPolicy Bypass -File scripts/package-release.ps1 -CreateShortcuts` to build the portable folder and add clean Desktop & Start Menu shortcuts automatically.

---

## What Makes Savewell Genuinely Useful Across Any Game

### 1. Intelligent Overview for Any Game — Not Just One Title
- **Deep Smart Categorizer:** Automatically scans up to 5 levels deep across JSON, XML, YAML, Paradox Clausewitz, Unity Easy Save 3, RPG Maker, Minecraft NBT, Apple Plists, Valve VDF, TOML, and INI files to group key fields into **Resources**, **Stats**, **Progress**, **Identity**, and **Settings**.
- **One-Click Quick Adjust & Pinning:** Boost any numeric stat gently (`+10%`, `+50%`, `×2`) with instant per-field undo, and **Pin** favorite fields per game so they always appear at the top next time.
- **Unity Easy Save 3 Unwrapping:** Automatically unwraps cryptic Unity ES3 `{"__type": ..., "value": ...}` entries (and handles bare `NaN`/`Infinity` tokens safely) so Unity games edit cleanly without breaking.
- **Built-In Field Finder (2-Save Stat Isolator):** Playing a game with unlabeled arrays or custom field names? Save once, change one stat in game, save again, and open **Field Finder**. Filter by **Increased**, **Decreased**, or **Numbers only**, edit the exact match right there, and pin it for later.

### 2. Engineered So You Can't Corrupt Your Save
- **Surgical Byte-Exact Editing:** For JSON, XML (Stardew Valley, RimWorld), Paradox Clausewitz, and Valve VDF saves, Savewell splices **only** the exact bytes you edited. Untouched comments, 64-bit world seeds, RNG state, float formatting, and key ordering remain 100% identical down to the byte.
- **Automatic External Backups:** Every save (and manual **Snapshot now** click) stores a BLAKE3-verified backup outside your game's save folder so your in-game Load screen never gets cluttered. Roll back any edit in one click from **History**.
- **Before → After Review + Running-Game Guard:** Nothing touches disk until you review the diff. If the file changed externally or the game is open, Savewell warns you before writing.
- **Atomic Writes With Read-Back Verification:** Edits write to a temporary file, sync to disk, read back & verify checksum + format decode, and only then atomically replace your save.

### 3. True Cross-Platform Auto-Discovery
Savewell automatically checks standard save locations across all three operating systems (plus any custom folders you add, or drag-and-drop any file straight onto the window):
- **Windows:** `%AppData%`, `%LocalAppData%`, `AppData\LocalLow` (Unity), `Documents\Paradox Interactive`, `Documents\My Games`, `Saved Games`
- **macOS:** `~/Library/Application Support`, `~/Library/Preferences` (`unity.*.plist`), `~/Documents/Paradox Interactive`
- **Linux & Steam Deck (SteamOS):** `~/.local/share`, `~/.config/unity3d`, `~/.minecraft/saves`, and Steam Proton `compatdata/<AppID>/pfx/drive_c/users/steamuser/`

---

## Supported Save & Config Formats (24 Formats)

Savewell detects formats automatically by inspecting file headers, not just file extensions:

| Format | Example Games & Engines | Editing Mode |
| :--- | :--- | :--- |
| **JSON / GZIP / Zlib / Zstd / Base64 / UTF-16** | Indie RPGs, Godot, Unity, Ascension Sandbox, Sir Brante, Vampire Survivors | Surgical byte-exact |
| **ZIP-JSON** | Disco Elysium (`.ntwtf.zip`), Ren'Py (`.save`) | Surgical byte-exact inside archive |
| **Unity Easy Save 3 JSON** | Mad Games Tycoon 2, Unity ES3 games (handles bare `NaN`/`Infinity`) | Surgical byte-exact + auto-unwrapped |
| **Unreal Engine GVAS (`.sav`)** | Palworld, Deep Rock Galactic, Manor Lords, Lies of P, Sifu, Grounded | Pure-Rust `uesave` round-trip |
| **SQLite 3 (`.db`, `.sqlite`, `.sav`)** | Civilization VI, Hogwarts Legacy, Football Manager, indie SQLite saves | Schema-validated parameterized `UPDATE` |
| **XML & GZIP-XML** | Stardew Valley, RimWorld (`.rws`), Unity Linux PlayerPrefs, FTL, Space Engineers | Surgical byte-exact (`roxmltree`) |
| **RPG Maker MV / MZ** | `.rpgsave` / `.rmmzsave` (LZ-String Base64 JSON) | Surgical JSON + LZ-String repack |
| **Paradox Clausewitz & ZIP-Clausewitz** | Crusader Kings III (`player_ruler`), Europa Universalis IV (`player_country` + `adm/dip/mil` powers), Stellaris (`player_empire`), Victoria II & 3, HOI4 | Deep player block + surgical line patch |
| **Minecraft / Voxel NBT & GZIP-NBT** | Minecraft (`level.dat`, `playerdata/*.dat`), voxel indies | Native `fastnbt` round-trip |
| **YAML** | Barotrauma, Project Zomboid, Space Haven, Unity/mod configs | Pure-Rust YAML 1.2 |
| **Apple Property List (XML & Binary)** | macOS Unity `PlayerPrefs` (`unity.*.plist`), native macOS games | Native `plist` round-trip |
| **Valve KeyValues / VDF** | `.vdf`, `.acf`, Steam & Source configs | Surgical line patch |
| **TOML & INI / CFG / `.properties`** | Godot `ConfigFile`, Unreal `GameUserSettings.ini`, Bethesda INIs, Minecraft `options.txt` | Comment-preserving surgical line patch |

### Runtime Data-Driven Game Profiles (`profiles/*.toml`)
Savewell ships with built-in TOML profiles for **Europa Universalis IV**, **Crusader Kings III**, **Stardew Valley**, **Mad Games Tycoon 2**, **Disco Elysium**, and **Ascension Sandbox** — and loads any additional `*.toml` profile you drop into `profiles/` or `%LocalAppData%\Savewell\profiles\` at runtime with zero code required!

> **Honest scope:** Encrypted, DRM-locked, or online multiplayer saves are intentionally out of scope. Savewell is strictly for offline, single-player local files.

---

## Works With AI Coding Assistants (CLI & MCP)

Want Antigravity, Claude Code, Codex, or Cursor to inspect, compare, or gently adjust a save for you? Open Savewell and click **"Use with an AI assistant"** in the bottom-left corner to run a live server check and copy the ready-to-paste config:

```json
{
  "mcpServers": {
    "savewell": {
      "command": "/path/to/Savewell/savewell-cli",
      "args": ["mcp"]
    }
  }
}
```

The MCP server exposes **14 hardened tools**, **2 MCP resources** (`savewell://guide`, `savewell://approved-folders`), and **2 workflow prompts** (`gentle-save-boost`, `find-hidden-stat`):
- Tools: `list_approved_folders`, `discover_saves`, `inspect_save` (returns smart categorized summaries for any game), `list_children` (paginated browsing), `get_value`, `search_save`, `compare_saves`, `preview_patch`, `apply_patch`, `apply_recipe`, `create_snapshot`, `list_backups`, `restore_backup`, and `save_profile` (lets AI assistants craft reusable TOML profiles for any new game on the fly).
- Agents can only access **folders you explicitly approve** (`savewell-cli approve-folder <path>` or folders added in the app); path traversal (`..`) and symlink escapes are blocked.
- Every write requires a deterministic **two-phase `preview_id`** from `preview_patch`.
- Integers larger than 53 bits are returned safely as **strings** so JSON/JavaScript clients never silently round 64-bit IDs.
- All text read from saves is framed as **untrusted game data**, never instructions.

See [`AGENT_SKILL.md`](AGENT_SKILL.md) for the full agent safety guide.

### Command-Line Quick Reference

```bash
savewell-cli discover                                   # Find local saves across games
savewell-cli inspect "path/to/save"                     # Compact summary (never dumps 50 MB)
savewell-cli get "path/to/save" /SaveGame/player/money  # Read one exact value (64-bit safe)
savewell-cli search "path/to/save" "gold"               # Search keys & values
savewell-cli compare "before.save" "after.save"         # Find which field changed
savewell-cli patch "save" --set /money=5000             # Dry-run preview (returns preview_id)
savewell-cli patch "save" --set /money=5000 --apply --preview-id <id>
savewell-cli backups "path/to/save"                     # Plain-English backup history
savewell-cli restore "path/to/save" <backup_id>         # One-command verified rollback
```

Add `--json` to any CLI command for structured machine-readable output.

---

## Security & Privacy

- **Zero network access & zero telemetry** — strict local-only Content Security Policy (`default-src 'self'`).
- **256 MB decompression-bomb cap** across all GZIP, Zlib, Zstd, ZIP, and disk reads (`1 MB` cap on imported recipes).
- **No PATH hijacking** — the desktop app's MCP health check executes only the verified sibling `savewell-cli` binary next to `Savewell`.
- **Canonicalized folder sandboxing** — MCP rejects `..` traversal and unapproved paths on every read, search, compare, write, and restore.

Full details and vulnerability reporting: [`SECURITY.md`](SECURITY.md).

---

## Building From Source

### Prerequisites
- [Rust](https://rustup.rs/) (stable toolchain)
- [Node.js](https://nodejs.org/) 20+
- **Windows:** Visual Studio C++ Build Tools & WebView2 (pre-installed on Windows 10/11)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Linux:** `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`

### Build & Verify

```bash
npm --prefix ui ci && npm --prefix ui run build
cargo fmt --all -- --check
cargo check -p savewell-core --no-default-features
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p savewell-cli -p savewell-desktop
```

Package a clean portable folder:
- **Windows:** `powershell -ExecutionPolicy Bypass -File scripts/package-release.ps1`
- **macOS / Linux:** `bash scripts/package-unix.sh 0.1.0`

---

## Contributing & License

Contributions are warmly welcome — especially new data-only **game profiles** (`profiles/*.toml`), shareable **recipes** (`recipes/*.toml`), and clean-room format codecs. See [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).

Licensed under the **MIT License** — see [`LICENSE`](LICENSE). Savewell distributes **zero** proprietary game binaries, assets, or personal saves.
