# Savewell Architecture

**Savewell** is an open-source, local-first save editor for offline single-player games — built on a single surgical byte-exact Rust core for both humans and coding agents.

## Design Goals

1. **Surgical byte-exact editing:** Splice only the targeted JSON byte spans in the unpacked UTF-8 buffer (`surgical.rs`), leaving 100% of untouched bytes — 64-bit integers, `\u0027` escapes, floats, and key ordering — bit-for-bit identical.
2. **Two-phase guarded writes:** Every write goes through `preview` → `apply(preview_id)` with `blake3` stale-file detection, `sysinfo` running-game checks, automatic `blake3`-verified backups outside the game's save directory (`%LocalAppData%\Savewell\backups\`), atomic `tempfile` replacement, and post-write read-back verification.
3. **WASM-ready pure core:** OS/filesystem/process dependencies are gated behind the `os` Cargo feature so `savewell-core --no-default-features` compiles cleanly for future browser WASM targets.
4. **Two first-class interfaces on one core:**
   - **Humans:** Warm, jargon-free Tauri v2 desktop app (embedded via `custom-protocol`) with tactile sliders, plain-English Before → After review, save history timeline with one-click restore, and raw tools tucked under **Advanced**.
   - **Coding Agents:** Structured `--json` CLI (`savewell`) and hardened MCP stdio server (`savewell mcp`) with approved-folder isolation, >53-bit integer string protection, and untrusted-data framing.
5. **Extensible across games:** Separate the universal format engine (GZIP-JSON, Zlib-JSON, Zstd-JSON, Raw JSON, TOML, INI) from declarative TOML profiles (`profiles/*.toml`), shareable TOML recipes (`recipes/*.toml`), and "Compare two saves" discovery.

## Workspace Layout

- `crates/savewell-core`: Surgical byte-span patcher, format codecs, save comparison, TOML recipes, two-phase safety guards, backup/restore manager, and Ascension Sandbox profile adapter.
- `crates/savewell-cli`: `savewell` CLI (`discover`, `inspect`, `get`, `search`, `compare`, `patch`, `backups`, `restore`, `approve-folder`, `export`, `mcp`).
- `src-tauri`: Thin Tauri v2 desktop shell (`custom-protocol` enabled by default so `savewell-desktop.exe` embeds `ui/dist` directly).
- `ui`: React + TypeScript + Vite desktop interface.
- `profiles`: Declarative TOML game profiles (`ascension-sandbox.toml`).
- `recipes`: Shareable data-only TOML edit recipes (`gentle-early-boost.toml`).
