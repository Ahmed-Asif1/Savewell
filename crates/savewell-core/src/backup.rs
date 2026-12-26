use crate::error::{Result, SavewellError};
use crate::format::{decode_bytes, FormatKind};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupEntry {
    pub id: String,
    pub created_at: String,
    pub original_path: PathBuf,
    pub backup_path: PathBuf,
    pub blake3: String,
    pub size_bytes: u64,
    pub summary: String,
    pub note: Option<String>,
}

pub fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Returns the top-level Savewell backups directory (`%LocalAppData%\Savewell\backups`).
pub fn backup_root_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Savewell")
        .join("backups")
}

/// Always stores backups outside the game's save scan folder (`%LocalAppData%\Savewell\backups\`)
/// so game menus never get polluted by backup files.
pub fn backup_dir_for(save_path: &Path) -> Result<PathBuf> {
    let canonical = fs::canonicalize(save_path).unwrap_or_else(|_| save_path.to_path_buf());
    let file_name = canonical
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| {
            SavewellError::Backup(format!("Invalid file name: {}", save_path.display()))
        })?;
    let path_hash = blake3_hex(canonical.to_string_lossy().as_bytes());
    let base = backup_root_dir();
    Ok(base.join(format!("{}_{}", file_name, &path_hash[..10])))
}

pub fn create_backup(save_path: &Path, summary: &str, note: Option<&str>) -> Result<BackupEntry> {
    let bytes = fs::read(save_path).map_err(|e| SavewellError::Io {
        path: save_path.to_path_buf(),
        source: e,
    })?;
    let hash = blake3_hex(&bytes);
    let now = Utc::now();
    let stamp = now.format("%Y%m%d-%H%M%S-%3f").to_string();
    let id = format!("{}_{}", stamp, &hash[..8]);

    let dir = backup_dir_for(save_path)?;
    fs::create_dir_all(&dir).map_err(|e| SavewellError::Io {
        path: dir.clone(),
        source: e,
    })?;

    let backup_path = dir.join(format!("{id}.bak"));
    let meta_path = dir.join(format!("{id}.meta.json"));

    fs::write(&backup_path, &bytes).map_err(|e| SavewellError::Io {
        path: backup_path.clone(),
        source: e,
    })?;

    let entry = BackupEntry {
        id,
        created_at: now.to_rfc3339(),
        original_path: save_path.to_path_buf(),
        backup_path,
        blake3: hash,
        size_bytes: bytes.len() as u64,
        summary: summary.to_string(),
        note: note.map(|s| s.to_string()),
    };

    let meta_json =
        serde_json::to_vec_pretty(&entry).map_err(|e| SavewellError::Serialize(e.to_string()))?;
    fs::write(&meta_path, meta_json).map_err(|e| SavewellError::Io {
        path: meta_path,
        source: e,
    })?;

    Ok(entry)
}

pub fn list_backups(save_path: &Path) -> Result<Vec<BackupEntry>> {
    let dir = backup_dir_for(save_path)?;
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    let read_dir = fs::read_dir(&dir).map_err(|e| SavewellError::Io {
        path: dir.clone(),
        source: e,
    })?;

    for item in read_dir.flatten() {
        let p = item.path();
        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            if name.ends_with(".meta.json") {
                if let Ok(raw) = fs::read(&p) {
                    if let Ok(entry) = serde_json::from_slice::<BackupEntry>(&raw) {
                        if entry.backup_path.exists() {
                            entries.push(entry);
                        }
                    }
                }
            }
        }
    }

    entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(entries)
}

pub fn restore_backup(save_path: &Path, backup_id: &str) -> Result<BackupEntry> {
    let backups = list_backups(save_path)?;
    let target = backups
        .into_iter()
        .find(|b| b.id == backup_id)
        .ok_or_else(|| SavewellError::Backup(format!("Backup '{backup_id}' not found")))?;

    let bytes = fs::read(&target.backup_path).map_err(|e| SavewellError::Io {
        path: target.backup_path.clone(),
        source: e,
    })?;
    let actual = blake3_hex(&bytes);
    if actual != target.blake3 {
        return Err(SavewellError::Backup(format!(
            "Backup checksum mismatch for '{backup_id}'"
        )));
    }

    if save_path.exists() {
        let _ = create_backup(
            save_path,
            &format!("Saved state before restoring {backup_id}"),
            None,
        );
    }

    atomic_replace(save_path, &bytes)?;
    Ok(target)
}

/// Writes to a `tempfile::NamedTempFile` in the target's parent directory,
/// reads it back to verify full round-trip decode & hash, then atomically persists into place.
pub fn atomic_write_verified(
    save_path: &Path,
    bytes: &[u8],
    expected_format: FormatKind,
) -> Result<()> {
    let expected_hash = blake3_hex(bytes);
    let parent = save_path.parent().ok_or_else(|| {
        SavewellError::Backup(format!(
            "Save path has no parent directory: {}",
            save_path.display()
        ))
    })?;

    let mut tmp = NamedTempFile::new_in(parent).map_err(|e| SavewellError::Io {
        path: parent.to_path_buf(),
        source: e,
    })?;
    tmp.write_all(bytes).map_err(|e| SavewellError::Io {
        path: tmp.path().to_path_buf(),
        source: e,
    })?;
    tmp.as_file().sync_all().map_err(|e| SavewellError::Io {
        path: tmp.path().to_path_buf(),
        source: e,
    })?;

    // Read back from disk and verify hash + full decode before replacing target
    let read_back = fs::read(tmp.path()).map_err(|e| SavewellError::Io {
        path: tmp.path().to_path_buf(),
        source: e,
    })?;
    if blake3_hex(&read_back) != expected_hash {
        return Err(SavewellError::Validation(
            "Temporary file read-back hash mismatch".into(),
        ));
    }
    let decoded = decode_bytes(&read_back, save_path)?;
    if decoded.format != expected_format {
        return Err(SavewellError::Validation(format!(
            "Round-trip format mismatch: expected {:?}, got {:?}",
            expected_format, decoded.format
        )));
    }

    tmp.persist(save_path).map_err(|e| SavewellError::Io {
        path: save_path.to_path_buf(),
        source: e.error,
    })?;

    Ok(())
}

fn atomic_replace(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target.parent().ok_or_else(|| {
        SavewellError::Backup(format!("Target has no parent: {}", target.display()))
    })?;
    let mut tmp = NamedTempFile::new_in(parent).map_err(|e| SavewellError::Io {
        path: parent.to_path_buf(),
        source: e,
    })?;
    tmp.write_all(bytes).map_err(|e| SavewellError::Io {
        path: tmp.path().to_path_buf(),
        source: e,
    })?;
    tmp.as_file().sync_all().map_err(|e| SavewellError::Io {
        path: tmp.path().to_path_buf(),
        source: e,
    })?;
    tmp.persist(target).map_err(|e| SavewellError::Io {
        path: target.to_path_buf(),
        source: e.error,
    })?;
    Ok(())
}
