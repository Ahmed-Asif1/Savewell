# Security Policy

Savewell handles local game save files and optionally exposes an MCP server for AI coding assistants. Because local tools and agent interfaces can become attack surfaces if built carelessly, Savewell enforces strict defense-in-depth safeguards.

## Security Model & Protections

1. **100% Local-Only Desktop App:**
   - Savewell makes zero outbound network requests and collects zero telemetry.
   - The Tauri v2 WebView enforces a locked-down Content Security Policy (`default-src 'self'; object-src 'none'; frame-ancestors 'none'`) and minimal Tauri capabilities (`core:default`, `dialog:default`).
2. **Decompression-Bomb & Resource Limits:**
   - All compressed save decoders (GZIP, Zlib, Zstd, ZIP) and disk reads enforce a hard **256 MB** upper bound (`MAX_DECOMPRESSED_BYTES`) to prevent zip-bomb / gzip-bomb memory exhaustion.
   - Imported TOML recipe files are capped at **1 MB**.
3. **MCP Agent Sandboxing:**
   - Every MCP tool (`discover_saves`, `inspect_save`, `get_value`, `search_save`, `compare_saves`, `preview_patch`, `apply_patch`, `list_backups`, `restore_backup`) enforces an explicit approved-folder allowlist (`verify_path_allowed`).
   - Explicit parent-directory traversal (`..`) segments are rejected up front, and target/root comparisons use canonicalized paths.
   - Every MCP response wraps game-sourced strings in an untrusted-data warning so text inside save files is never treated as agent instructions.
   - Writes require a deterministic BLAKE3 `preview_id` and fail closed if the target file changed on disk or if the game process is running.
4. **No PATH Hijacking:**
   - The desktop app's built-in MCP health check invokes only a verified sibling `savewell-cli` binary in the exact directory containing `Savewell.exe` — never arbitrary binaries from `PATH` or the current working directory.
5. **Data Integrity:**
   - JSON edits splice only targeted byte spans and validate full post-patch syntax before writing.
   - Writes use `tempfile` atomic replacement with full read-back hash and format verification after creating a BLAKE3-verified backup outside the game's save folder.

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.1.x` | Yes |

## Reporting a Vulnerability

If you discover a security vulnerability in Savewell (such as a sandbox escape, path traversal, arbitrary command execution, or crash on crafted save input):

1. **Please do not open a public GitHub issue** with exploit details.
2. Use GitHub's **Private Vulnerability Reporting** (Security tab → *Report a vulnerability*) on [Ahmed-Asif1/Savewell](https://github.com/Ahmed-Asif1/Savewell/security), or contact the maintainer directly via GitHub.
3. Include a minimal reproduction (synthetic file or steps) and the version you tested.

We will acknowledge reports promptly and publish a fix and advisory as quickly as possible.
