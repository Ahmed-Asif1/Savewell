//! Runtime safety guards (OS-only): running-game detection via `sysinfo`
//! and approved-folder allowlisting for coding agents.

use crate::error::{Result, SavewellError};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::{ProcessesToUpdate, System};

#[derive(Debug, Default, Serialize, Deserialize)]
struct AllowedFoldersConfig {
    folders: Vec<PathBuf>,
}

/// Checks whether any process matching `process_names` (case-insensitive substring) is running.
pub fn detect_running_process(process_names: &[&str]) -> Option<String> {
    if process_names.is_empty() {
        return None;
    }
    let mut sys = System::new().ok()?;
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let needles: Vec<String> = process_names
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();

    for proc_info in sys.processes().values() {
        let name = proc_info.name().to_string_lossy().to_ascii_lowercase();
        if needles.iter().any(|n| name.contains(n)) {
            return Some(proc_info.name().to_string_lossy().to_string());
        }
    }
    None
}

pub fn config_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Savewell")
        .join("allowed-folders.json")
}

pub fn approved_agent_folders() -> Vec<PathBuf> {
    let mut dirs_out = Vec::new();
    let cfg_path = config_path();
    if let Ok(raw) = fs::read(&cfg_path) {
        if let Ok(cfg) = serde_json::from_slice::<AllowedFoldersConfig>(&raw) {
            dirs_out.extend(cfg.folders);
        }
    }
    // Also include folders the user explicitly added in the desktop app
    dirs_out.extend(crate::discovery::list_custom_folders());
    dirs_out
}

pub fn approve_agent_folder(folder: &Path) -> Result<PathBuf> {
    let canonical = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let cfg_path = config_path();
    if let Some(parent) = cfg_path.parent() {
        fs::create_dir_all(parent).map_err(|e| SavewellError::Io {
            path: parent.to_path_buf(),
            source: e,
        })?;
    }
    let mut cfg = fs::read(&cfg_path)
        .ok()
        .and_then(|b| serde_json::from_slice::<AllowedFoldersConfig>(&b).ok())
        .unwrap_or_default();
    if !cfg.folders.iter().any(|p| p == &canonical) {
        cfg.folders.push(canonical.clone());
    }
    let data =
        serde_json::to_vec_pretty(&cfg).map_err(|e| SavewellError::Serialize(e.to_string()))?;
    fs::write(&cfg_path, data).map_err(|e| SavewellError::Io {
        path: cfg_path,
        source: e,
    })?;
    Ok(canonical)
}

/// Ensures `target` strictly lives inside one of the approved folders.
/// Rejects path-traversal segments (`..`), unresolved symlinks, and uncanonicalized roots.
pub fn verify_path_allowed(target: &Path, extra_allowed: &[PathBuf]) -> Result<()> {
    // Reject explicit parent-dir traversal segments up front
    if target
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(SavewellError::PathNotAllowed(target.to_path_buf()));
    }

    let canonical_target = match fs::canonicalize(target) {
        Ok(p) => p,
        Err(_) => {
            // For not-yet-existing targets, require an existing canonical parent + single clean filename
            let parent = target
                .parent()
                .ok_or_else(|| SavewellError::PathNotAllowed(target.to_path_buf()))?;
            let file_name = target
                .file_name()
                .ok_or_else(|| SavewellError::PathNotAllowed(target.to_path_buf()))?;
            let canonical_parent = fs::canonicalize(parent)
                .map_err(|_| SavewellError::PathNotAllowed(target.to_path_buf()))?;
            canonical_parent.join(file_name)
        }
    };

    let mut allowed = approved_agent_folders();
    allowed.extend_from_slice(extra_allowed);

    for root in allowed {
        let Ok(canonical_root) = fs::canonicalize(&root) else {
            continue;
        };
        if canonical_target.starts_with(&canonical_root) {
            return Ok(());
        }
    }
    Err(SavewellError::PathNotAllowed(target.to_path_buf()))
}
