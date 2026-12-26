# Community Game Profiles

Savewell works out of the box on **24 save formats** with zero configuration — its Smart Analyzer automatically discovers resources, stats, progress, and identity fields.

Adding a **data-only TOML profile** in this folder makes any game feel hand-crafted in Savewell:
- Plain-English labels & categories (`Resources`, `Stats`, `Progress`, `Identity`, `Settings`)
- Automatic running-game safety detection (`process_names`)
- Clean save titles (`title_pointer`)
- **Zero Rust code required** — Savewell loads `profiles/*.toml` automatically at runtime!

---

## Add Your Favorite Game in 15 Lines of TOML

Create `profiles/<your-game-slug>.toml`:

```toml
id = "my-favorite-rpg"
name = "My Favorite RPG"
process_names = ["MyFavoriteRPG.exe", "MyFavoriteRPG"]
detect_pointers = ["/player/gold", "/player/level"]
title_pointer = "/player/name"

[[fields]]
pointer = "/player/gold"
label = "Gold"
category = "Resources"

[[fields]]
pointer = "/player/level"
label = "Character Level"
category = "Progress"

[[fields]]
pointer = "/player/health"
label = "Current Health"
category = "Stats"
```

### How to Find Exact Field Pointers in 60 Seconds

1. **Desktop App (No Coding):** Open your save in Savewell → **Field Finder** → **Pick earlier save** (taken before earning gold or spending a point) → click **Pin** on the matching field → click **Save profile**. Savewell writes a ready-to-share `.toml` directly into `%LocalAppData%\Savewell\profiles\` (`~/Library/Application Support/Savewell/profiles/` on macOS, `~/.local/share/Savewell/profiles/` on Linux).
2. **CLI:** Run `savewell-cli compare before.sav after.sav` or `savewell-cli search save.sav gold`.
3. **AI Assistant (MCP):** Ask Claude, Cursor, or Antigravity: *"Inspect my save with Savewell and create a reusable profile using `save_profile`."*

---

## Submitting a PR

1. Copy your tested `.toml` file into `profiles/<game-slug>.toml`.
2. Make sure it contains **zero personal save data, character names, or game assets**.
3. Open a Pull Request — CI automatically verifies every profile parses cleanly!
