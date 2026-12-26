# AGENTS.md — Engineering & Quality Control Contract

> This repository builds **Savewell**: an open-source, warm Apple/Arc/Claude-minimalist local desktop save editor + coding-agent-first CLI & MCP server backed by a single surgical byte-exact Rust core.

## 1. Mission & Product Pillars

1. **Human-first minimalism:** Calm, jargon-free local desktop app (Tauri v2 + React + TypeScript). Plain-English labels, before/after review, plain-language history timeline with one-click restore, raw tools under **Advanced**.
2. **Agent-first ergonomics:** Structured CLI (`--json`) and built-in **MCP stdio server** (`savewell mcp`) sharing the exact same Rust core, enforcing approved save folders, two-phase `preview_id`, >53-bit integer string protection, and untrusted-data framing.
3. **Scalable multi-game architecture:**
   - **Format Layer:** GZIP-JSON, Zlib-JSON, Zstd-JSON, Raw JSON, TOML, INI/CFG.
   - **Profile & Recipe Layer:** Data-only TOML files in `profiles/*.toml` and `recipes/*.toml`, plus Compare Two Saves discovery.
4. **Open-source cleanliness:** Ship **zero** proprietary game binaries, DLLs, assets, or personal save files. Keep `originals/` strictly gitignored.

## 2. Hard Safety Invariants (NEVER Violate)

1. **Never modify `originals/`** — immutable archival data.
2. **Never mutate live game saves during automated tests** — use `tempfile::tempdir()` copies or synthetic fixtures.
3. **Backups MUST live outside the game's save scan directory** (`%LocalAppData%\Savewell\backups\`) so in-game Load menus are never polluted.
4. **Surgical byte-exact JSON editing & 64-bit integer protection:** Splice only targeted JSON byte spans so untouched bytes remain 100% identical; pass >53-bit integers as strings across IPC, CLI JSON, and MCP.
5. **Two-phase guarded atomic writes:** `preview` (`blake3` `preview_id`) → `apply` (refuse if file changed or game running unless forced) → backup → `tempfile` atomic write → read-back verification.
6. **Synced-field rule (`Dao` ↔ `Concepts`):** Any edit to Ascension Sandbox `Dao[name]` MUST keep `Concepts[name]` synchronized.

## 3. Quality Control Gates

Run `just check` before claiming done:
- `cargo fmt --all -- --check`
- `cargo check -p savewell-core --no-default-features`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `npm --prefix ui run build`
- `cargo build --release -p savewell-cli -p savewell-desktop` (with `custom-protocol` enabled so `savewell-desktop.exe` embeds `ui/dist` standalone).
