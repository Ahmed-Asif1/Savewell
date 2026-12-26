mod connect;
mod mcp;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use savewell_core::{
    approve_agent_folder, compare_values, discover_known_saves, extract_ascension_view,
    list_backups, parse_cli_value, restore_backup, surgical::raw_value_info, CommitOptions,
    PatchOp, ProfileId, Recipe, SaveDocument,
};
use serde_json::json;
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "savewell",
    version,
    about = "Surgical, byte-exact universal save editor CLI and MCP server for humans & coding agents"
)]
struct Cli {
    /// Emit machine-readable JSON output
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Auto-discover known local game saves
    Discover,

    /// Inspect save format, character summary, and safety status (read-only)
    Inspect { path: PathBuf },

    /// Read a value by JSON Pointer (64-bit integers returned safely as strings)
    Get { path: PathBuf, pointer: String },

    /// Search keys and values inside any save file
    Search {
        path: PathBuf,
        query: String,
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },

    /// Compare two save snapshots to discover where stats live ("learn by comparing")
    Compare {
        before: PathBuf,
        after: PathBuf,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },

    /// Preview (default) or apply (--apply) surgical byte-exact edits with automatic backup
    Patch {
        path: PathBuf,
        /// Set pointer=value (repeatable), e.g. --set /Characters/301/SpiritStones=50000
        #[arg(long = "set")]
        sets: Vec<String>,
        /// Remove pointer (repeatable)
        #[arg(long = "remove")]
        removes: Vec<String>,
        /// Apply a shareable TOML recipe file instead of manual --set flags
        #[arg(long)]
        recipe: Option<PathBuf>,
        /// Commit changes to disk (creates a verified backup outside the save folder first)
        #[arg(long)]
        apply: bool,
        /// Required preview token when chaining preview -> apply
        #[arg(long)]
        preview_id: Option<String>,
        /// Override running-game safety block
        #[arg(long)]
        force: bool,
        /// Allow writing to a newer/untested save version
        #[arg(long)]
        allow_unknown_version: bool,
        /// Optional backup note
        #[arg(long)]
        note: Option<String>,
    },

    /// List plain-language backup history for a save file
    Backups { path: PathBuf },

    /// Restore a save file from a verified backup ID
    Restore { path: PathBuf, backup_id: String },

    /// Approve an additional folder that coding agents are allowed to access via MCP
    ApproveFolder { folder: PathBuf },

    /// Export a decoded save to pretty JSON (read-only)
    Export {
        path: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },

    /// Auto-connect Savewell's local MCP server to Cursor, Claude Code, Claude Desktop, Antigravity, or Windsurf
    Connect {
        /// Auto-detect and connect all installed AI editors
        #[arg(long)]
        auto: bool,
        /// Connect a single specific client (cursor, claude, desktop, antigravity, windsurf)
        #[arg(long)]
        client: Option<String>,
        /// MCP tool profile: full (14 tools, default) or compact (6 daily tools)
        #[arg(long, default_value = "full")]
        profile: String,
        /// Preview which config files would be updated without writing
        #[arg(long)]
        dry_run: bool,
    },

    /// Run as a Model Context Protocol (MCP) stdio server for coding agents
    Mcp {
        /// Additional approved folder for this session (repeatable; useful for tests)
        #[arg(long = "allow-folder")]
        allow_folders: Vec<PathBuf>,
        /// Tool profile: full (14 tools, default) or compact (6 daily tools)
        #[arg(long, default_value = "full")]
        profile: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Connect {
            auto,
            client,
            profile,
            dry_run,
        } => {
            let results = connect::run_connect(client.as_deref(), auto, &profile, dry_run)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&results)?);
            } else if results.is_empty() {
                println!("No supported AI editors detected. Pass --client <cursor|claude|desktop|antigravity|windsurf>.");
            } else {
                for r in results {
                    println!(
                        "[{:<17}] {:<12} {}",
                        r.status,
                        r.client,
                        r.config_path.display()
                    );
                }
            }
            Ok(())
        }
        Commands::Mcp {
            allow_folders,
            profile,
        } => mcp::run_stdio_server(allow_folders, &profile),
        Commands::Discover => {
            let saves = discover_known_saves();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&saves)?);
            } else if saves.is_empty() {
                println!("No saves discovered in known game directories.");
            } else {
                for s in saves {
                    println!(
                        "{:<18} | {:<11} | {:<24} | {} ({} KB)",
                        s.game_name,
                        s.slot_label,
                        s.character.as_deref().unwrap_or(&s.file_name),
                        s.path.display(),
                        s.size_bytes / 1024
                    );
                }
            }
            Ok(())
        }
        Commands::Inspect { path } => {
            let doc = SaveDocument::open(&path)?;
            let meta = doc.metadata();
            let ascension = if doc.profile == ProfileId::AscensionSandbox {
                extract_ascension_view(&doc).ok()
            } else {
                None
            };
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "metadata": meta,
                        "ascension": ascension,
                    }))?
                );
            } else {
                println!("File:    {}", meta.path.display());
                println!("Format:  {} ({})", meta.format_label, meta.technical_format);
                println!("Game:    {}", meta.profile_label);
                println!("Size:    {} bytes", meta.size_bytes);
                println!("BLAKE3:  {}", meta.blake3);
                if let Some(reason) = &meta.read_only_reason {
                    println!("Notice:  {reason}");
                }
                if meta.game_running {
                    println!(
                        "Warning: Game appears to be running ({})",
                        meta.running_process_name.as_deref().unwrap_or("active")
                    );
                }
                if let Some(a) = ascension {
                    println!(
                        "\nCharacter: {} (PlayerId: {})",
                        a.display_name, a.player_id
                    );
                    println!(
                        "World:     {} (Year {}, Era: {})",
                        a.world_name, a.year, a.qi_era
                    );
                    println!(
                        "Realm:     {} Stage {} | Qi: {:.2} | Foundation: {:.1}",
                        a.cultivation.realm,
                        a.cultivation.stage,
                        a.cultivation.qi,
                        a.cultivation.foundation
                    );
                    println!(
                        "Attrs:     STR {} AGI {} CON {} SPI {} CMP {} LUK {} CHA {}",
                        a.attributes.strength,
                        a.attributes.agility,
                        a.attributes.constitution,
                        a.attributes.spirit,
                        a.attributes.comprehension,
                        a.attributes.luck,
                        a.attributes.charm
                    );
                    println!(
                        "Resources: Spirit Stones {} | Dao Heart {:.1} | Bloodline {:.1}%",
                        a.spirit_stones, a.dao_heart, a.bloodline_purity
                    );
                }
            }
            Ok(())
        }
        Commands::Get { path, pointer } => {
            let doc = SaveDocument::open(&path)?;
            let val = doc
                .get_value(&pointer)?
                .with_context(|| format!("Field not found: {pointer}"))?;
            let (raw, is_large) = raw_value_info(&val);
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "pointer": pointer,
                        "raw": raw,
                        "is_large_int": is_large,
                        "value": if is_large { json!(raw) } else { val }
                    }))?
                );
            } else {
                println!("{raw}");
            }
            Ok(())
        }
        Commands::Search { path, query, limit } => {
            let doc = SaveDocument::open(&path)?;
            let hits = doc.search(&query, limit)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&hits)?);
            } else if hits.is_empty() {
                println!("No matches for '{query}'.");
            } else {
                for h in hits {
                    println!("{}  [{}]  {}", h.pointer, h.value_kind, h.preview);
                }
            }
            Ok(())
        }
        Commands::Compare {
            before,
            after,
            limit,
        } => {
            let doc_a = SaveDocument::open(&before)?;
            let doc_b = SaveDocument::open(&after)?;
            let changes = compare_values(doc_a.root()?, doc_b.root()?, limit);
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&changes)?);
            } else if changes.is_empty() {
                println!("No differences found between the two saves.");
            } else {
                println!("Found {} difference(s):", changes.len());
                for c in changes {
                    println!(
                        "  [{}] {} : {} -> {}",
                        c.kind,
                        c.pointer,
                        c.before.as_deref().unwrap_or("—"),
                        c.after.as_deref().unwrap_or("—")
                    );
                }
            }
            Ok(())
        }
        Commands::Patch {
            path,
            sets,
            removes,
            recipe,
            apply,
            preview_id,
            force,
            allow_unknown_version,
            note,
        } => {
            let mut doc = SaveDocument::open(&path)?;
            let mut ops = Vec::new();

            if let Some(recipe_path) = recipe {
                let src = fs::read_to_string(&recipe_path)?;
                let parsed = Recipe::parse_toml(&src)?;
                let pid = doc
                    .get_value("/PlayerId")?
                    .and_then(|v| v.as_i64())
                    .map(|n| n.to_string());
                ops.extend(parsed.to_patch_ops(pid.as_deref())?);
            }

            for item in sets {
                let (ptr, raw_val) = item
                    .split_once('=')
                    .with_context(|| format!("Expected POINTER=VALUE, got '{item}'"))?;
                ops.push(PatchOp::Set {
                    pointer: ptr.to_string(),
                    value: parse_cli_value(raw_val),
                    label: None,
                });
            }
            for ptr in removes {
                ops.push(PatchOp::Remove {
                    pointer: ptr,
                    label: None,
                });
            }
            if ops.is_empty() {
                bail!("Provide --set POINTER=VALUE, --remove POINTER, or --recipe FILE");
            }

            if !apply {
                let preview = doc.preview(&ops)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&preview)?);
                } else {
                    println!(
                        "Preview {} ({} change(s)) — pass --apply --preview-id {} to write:",
                        preview.preview_id,
                        preview.diffs.len(),
                        preview.preview_id
                    );
                    if preview.game_running {
                        println!("  WARNING: Game is currently running; close it before saving.");
                    }
                    for d in &preview.diffs {
                        println!(
                            "  {} ({}): {} -> {}",
                            d.label, d.pointer, d.before_display, d.after_display
                        );
                        if let Some(w) = &d.warning {
                            println!("    Note: {w}");
                        }
                    }
                }
            } else {
                let res = doc.commit(
                    &ops,
                    CommitOptions {
                        preview_id,
                        force_if_running: force,
                        allow_unknown_version,
                        note,
                    },
                )?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&res)?);
                } else {
                    println!(
                        "Saved {} change(s) cleanly (surgical byte-exact: {}).",
                        res.diffs.len(),
                        res.surgical_byte_exact
                    );
                    println!("Summary:   {}", res.plain_summary);
                    println!("Backup ID: {}", res.backup.id);
                    println!("Backup at: {}", res.backup.backup_path.display());
                }
            }
            Ok(())
        }
        Commands::Backups { path } => {
            let entries = list_backups(&path)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&entries)?);
            } else if entries.is_empty() {
                println!("No backups found for {}", path.display());
            } else {
                for b in entries {
                    println!(
                        "{} | {} | {} | {}",
                        b.id,
                        b.created_at,
                        b.summary,
                        b.note.as_deref().unwrap_or("")
                    );
                }
            }
            Ok(())
        }
        Commands::Restore { path, backup_id } => {
            let restored = restore_backup(&path, &backup_id)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&restored)?);
            } else {
                println!("Restored {} from backup {}", path.display(), restored.id);
            }
            Ok(())
        }
        Commands::ApproveFolder { folder } => {
            let approved = approve_agent_folder(&folder)?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "approved": approved }))?
                );
            } else {
                println!(
                    "Approved save folder for coding agents: {}",
                    approved.display()
                );
            }
            Ok(())
        }
        Commands::Export { path, out } => {
            let doc = SaveDocument::open(&path)?;
            let pretty = doc.export_pretty_json()?;
            fs::write(&out, pretty)?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "exported_to": out,
                        "format": doc.format,
                    }))?
                );
            } else {
                println!("Exported decoded JSON to {}", out.display());
            }
            Ok(())
        }
    }
}
