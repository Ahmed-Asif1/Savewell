# Handoff — Savewell (Universal Save Editor & Agent Toolkit)

## Current Status

- **Workspace:** Cleanly migrated and renamed to **Savewell** (`crates/savewell-core`, `crates/savewell-cli`, `src-tauri`, `ui`, `profiles/ascension-sandbox.toml`, `recipes/gentle-early-boost.toml`, `AGENT_SKILL.md`, `justfile`, `.github/workflows/ci.yml`).
- **Core engine:** Surgical byte-span JSON patcher verified byte-exact on a 58.6 MB real Ascension Sandbox save (only the 2 edited bytes changed out of 58,590,558 bytes). Compiles with `--no-default-features` (WASM-ready pure core).
- **Safety:** `blake3` `preview_id` stale-file guard, `sysinfo` running-game block, `tempfile` atomic write + read-back verification, backups stored outside game save directories in `%LocalAppData%\Savewell\backups\`, approved-folder allowlist in MCP, and automatic `Dao` ↔ `Concepts` synchronization.
- **Desktop app:** Tauri v2 with `default = ["custom-protocol"]` so `target/release/savewell-desktop.exe` embeds `ui/dist` directly with zero dev server required.

## Verification Commands

- `just check` (or `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo check -p savewell-core --no-default-features`, `npm --prefix ui run build`)
- `cargo build --release -p savewell-cli -p savewell-desktop`
