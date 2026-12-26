//! Safe one-command MCP client auto-wiring for Cursor, Claude Code, Claude Desktop,
//! Antigravity, and Windsurf — modeled after hardened symlink-checked atomic JSON merging.

use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const MAX_CONFIG_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct ConnectResult {
    pub client: String,
    pub config_path: PathBuf,
    pub status: String,
    pub dry_run: bool,
}

#[derive(Debug, Clone)]
struct Candidate {
    client: &'static str,
    path: PathBuf,
    detected: bool,
}

pub fn run_connect(
    client: Option<&str>,
    auto: bool,
    profile: &str,
    dry_run: bool,
) -> Result<Vec<ConnectResult>> {
    let cli_path = std::env::current_exe()
        .context("Could not resolve current savewell-cli executable path")?;
    let mut args = vec!["mcp".to_string()];
    if profile.eq_ignore_ascii_case("compact") {
        args.push("--profile".to_string());
        args.push("compact".to_string());
    }

    let candidates = discover_candidates();
    let targets: Vec<Candidate> = if let Some(c) = client {
        let lower = c.trim().to_ascii_lowercase();
        let matched: Vec<Candidate> = candidates
            .into_iter()
            .filter(|cand| cand.client == lower)
            .collect();
        if matched.is_empty() {
            bail!(
                "Unsupported client '{c}'. Supported clients: cursor, claude, desktop, antigravity, windsurf"
            );
        }
        // Pick first existing/detected path for that client, else the primary default path.
        if let Some(found) = matched.iter().find(|cand| cand.detected) {
            vec![found.clone()]
        } else {
            vec![matched[0].clone()]
        }
    } else if auto {
        let mut chosen = Vec::new();
        let mut seen_clients = std::collections::HashSet::new();
        for cand in candidates {
            if cand.detected && seen_clients.insert(cand.client) {
                chosen.push(cand);
            }
        }
        chosen
    } else {
        bail!("Specify `--auto` or `--client <cursor|claude|desktop|antigravity|windsurf>`");
    };

    let mut results = Vec::new();
    for target in targets {
        let status = merge_mcp_config(&target.path, &cli_path, &args, dry_run)?;
        results.push(ConnectResult {
            client: target.client.to_string(),
            config_path: target.path,
            status,
            dry_run,
        });
    }
    Ok(results)
}

fn discover_candidates() -> Vec<Candidate> {
    let mut out = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return out;
    };

    // 1. Cursor
    let cursor = home.join(".cursor").join("mcp.json");
    out.push(Candidate {
        client: "cursor",
        detected: cursor.exists() || home.join(".cursor").is_dir(),
        path: cursor,
    });

    // 2. Antigravity
    let agy = home
        .join(".gemini")
        .join("antigravity")
        .join("mcp_config.json");
    out.push(Candidate {
        client: "antigravity",
        detected: agy.exists() || home.join(".gemini").join("antigravity").is_dir(),
        path: agy,
    });

    // 3. Claude Code (~/.claude.json)
    let claude = home.join(".claude.json");
    out.push(Candidate {
        client: "claude",
        detected: claude.exists() || home.join(".claude").is_dir(),
        path: claude,
    });

    // 4. Windsurf (~/.codeium/windsurf/mcp_config.json)
    let windsurf = home
        .join(".codeium")
        .join("windsurf")
        .join("mcp_config.json");
    out.push(Candidate {
        client: "windsurf",
        detected: windsurf.exists() || home.join(".codeium").join("windsurf").is_dir(),
        path: windsurf,
    });

    // 5. Claude Desktop (Windows MSIX / Claude-Data / Roaming, macOS Application Support, Linux XDG)
    #[cfg(windows)]
    {
        if let Some(local) = dirs::data_local_dir() {
            let claude_data = local.join("Claude-Data");
            if let Ok(entries) = fs::read_dir(&claude_data) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_dir() {
                        let cfg = p.join("claude_desktop_config.json");
                        if cfg.exists() {
                            out.push(Candidate {
                                client: "desktop",
                                detected: true,
                                path: cfg,
                            });
                        }
                    }
                }
            }
            let packages = local.join("Packages");
            if let Ok(entries) = fs::read_dir(&packages) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("Claude_") {
                        let cfg = entry
                            .path()
                            .join("LocalCache")
                            .join("Roaming")
                            .join("Claude")
                            .join("claude_desktop_config.json");
                        out.push(Candidate {
                            client: "desktop",
                            detected: cfg.exists()
                                || cfg.parent().is_some_and(|parent| parent.is_dir()),
                            path: cfg,
                        });
                    }
                }
            }
        }
        if let Some(roaming) = dirs::config_dir() {
            let cfg = roaming.join("Claude").join("claude_desktop_config.json");
            out.push(Candidate {
                client: "desktop",
                detected: cfg.exists() || roaming.join("Claude").is_dir(),
                path: cfg,
            });
        }
    }

    #[cfg(target_os = "macos")]
    {
        let cfg = home
            .join("Library")
            .join("Application Support")
            .join("Claude")
            .join("claude_desktop_config.json");
        out.push(Candidate {
            client: "desktop",
            detected: cfg.exists() || cfg.parent().is_some_and(|p| p.is_dir()),
            path: cfg,
        });
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(cfg_dir) = dirs::config_dir() {
            let cfg = cfg_dir.join("Claude").join("claude_desktop_config.json");
            out.push(Candidate {
                client: "desktop",
                detected: cfg.exists() || cfg_dir.join("Claude").is_dir(),
                path: cfg,
            });
        }
    }

    out
}

fn assert_safe_target(target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        if let Ok(meta) = fs::symlink_metadata(parent) {
            if meta.file_type().is_symlink() {
                bail!(
                    "Refusing to write inside symlinked MCP config directory: {}",
                    parent.display()
                );
            }
        }
    }
    if let Ok(meta) = fs::symlink_metadata(target) {
        if meta.file_type().is_symlink() {
            bail!(
                "Refusing to modify symlinked MCP config: {}",
                target.display()
            );
        }
        if !meta.is_file() {
            bail!(
                "Target MCP config is not a regular file: {}",
                target.display()
            );
        }
        if meta.len() > MAX_CONFIG_BYTES {
            bail!(
                "Target MCP config exceeds {} bytes: {}",
                MAX_CONFIG_BYTES,
                target.display()
            );
        }
    }
    Ok(())
}

fn merge_mcp_config(
    target: &Path,
    cli_path: &Path,
    args: &[String],
    dry_run: bool,
) -> Result<String> {
    assert_safe_target(target)?;

    let mut root: Value = if target.exists() {
        let raw = fs::read_to_string(target)
            .with_context(|| format!("Could not read {}", target.display()))?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw)
                .with_context(|| format!("Invalid JSON in {}", target.display()))?
        }
    } else {
        json!({})
    };

    let obj = root
        .as_object_mut()
        .context("MCP config root must be a JSON object")?;
    let servers = obj
        .entry("mcpServers")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .context("`mcpServers` must be a JSON object")?;

    let desired = json!({
        "command": cli_path.display().to_string(),
        "args": args
    });

    if servers.get("savewell") == Some(&desired) {
        return Ok("already_connected".to_string());
    }

    servers.insert("savewell".to_string(), desired);

    if dry_run {
        return Ok("would_update".to_string());
    }

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        let pretty = serde_json::to_string_pretty(&root)?;
        tmp.write_all(pretty.as_bytes())?;
        tmp.write_all(b"\n")?;
        tmp.flush()?;
        tmp.persist(target)
            .map_err(|e| anyhow::anyhow!("Could not persist {}: {}", target.display(), e.error))?;
    }

    Ok("connected".to_string())
}
