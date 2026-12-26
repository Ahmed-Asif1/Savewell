# Savewell MCP Directory Listing & AI Editor Setup

Copy-paste setup and directory metadata for **Cursor**, **Claude Desktop**, **Claude Code**, **Antigravity**, **Windsurf**, and **Smithery**.

## Summary

- **Name**: Savewell (`savewell`)
- **Tagline**: Surgical, byte-exact local save editor for offline single-player games — built for both humans and AI assistants.
- **Short description**:
  Local-first Rust MCP server supporting 24 save formats (JSON, GZIP/ZIP/Zlib/Zstd JSON, Unreal Engine GVAS, SQLite 3, Paradox Clausewitz EU4/CK3/Vic2/Stellaris, Unity ES3, XML Stardew/RimWorld, RPG Maker, Minecraft NBT, YAML, VDF, Apple Plist, TOML, INI). Enforces approved save folders, mandatory `preview_patch` → `apply_patch(preview_id)` approval, external verified backups, >53-bit integer protection, and agent-craftable TOML profiles (`save_profile`).
- **Transport**: Local stdio (`savewell-cli mcp`)
- **Privacy & Security**: 100% offline. Never phones home, never executes save scripts, never writes outside user-approved folders, and wraps all read values as untrusted game data.

---

## One-Command Auto-Connect

Instead of editing JSON files by hand, run:

```bash
# Auto-detect and safely wire Cursor, Claude Code, Claude Desktop, Antigravity, and Windsurf
savewell-cli connect --auto

# Preview changes without writing
savewell-cli connect --auto --dry-run

# Or connect one editor in compact 6-tool mode
savewell-cli connect --client cursor --profile compact
```

You can also click **"Use with an AI assistant" → "Auto-connect editors"** right inside the Savewell desktop app.

---

## Two MCP Tool Profiles

- **Full (default, 14 tools)**: `list_approved_folders`, `discover_saves`, `inspect_save`, `list_children`, `get_value`, `search_save`, `compare_saves`, `preview_patch`, `apply_patch`, `apply_recipe`, `create_snapshot`, `list_backups`, `restore_backup`, `save_profile`.
- **Compact (`--profile compact` or `SAVEWELL_MCP_PROFILE=compact`, 6 daily tools)**: `discover_saves`, `inspect_save`, `search_save`, `preview_patch`, `apply_patch`, `restore_backup`.

Every tool includes standard MCP annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`) so AI clients can auto-approve safe read-only inspections while confirming writes.

---

## Manual Copy-Paste Config (Cursor / Claude Desktop / Windsurf / Antigravity)

```json
{
  "mcpServers": {
    "savewell": {
      "command": "/path/to/savewell-cli",
      "args": ["mcp"]
    }
  }
}
```

Compact 6-tool mode:

```json
{
  "mcpServers": {
    "savewell": {
      "command": "/path/to/savewell-cli",
      "args": ["mcp", "--profile", "compact"]
    }
  }
}
```

## Claude Code Plugin Marketplace

```bash
claude plugin marketplace add Ahmed-Asif1/Savewell
claude plugin install savewell@savewell
```
