use crate::error::{Result, SavewellError};
use crate::surgical::raw_value_info;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PatchOp {
    Set {
        pointer: String,
        value: Value,
        #[serde(default)]
        label: Option<String>,
    },
    Remove {
        pointer: String,
        #[serde(default)]
        label: Option<String>,
    },
}

impl PatchOp {
    pub fn pointer(&self) -> &str {
        match self {
            PatchOp::Set { pointer, .. } | PatchOp::Remove { pointer, .. } => pointer,
        }
    }

    pub fn label(&self) -> Option<&str> {
        match self {
            PatchOp::Set { label, .. } | PatchOp::Remove { label, .. } => label.as_deref(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffEntry {
    pub pointer: String,
    pub label: String,
    pub before_display: String,
    pub after_display: String,
    pub is_large_int: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchPreview {
    pub preview_id: String,
    pub file_blake3: String,
    pub game_running: bool,
    pub running_process_name: Option<String>,
    pub read_only_reason: Option<String>,
    pub diffs: Vec<DiffEntry>,
    pub plain_summary: String,
}

pub fn decode_pointer_tokens(pointer: &str) -> Result<Vec<String>> {
    if pointer.is_empty() {
        return Ok(Vec::new());
    }
    if !pointer.starts_with('/') {
        return Err(SavewellError::InvalidPointer(pointer.to_string()));
    }
    Ok(pointer[1..]
        .split('/')
        .map(|s| s.replace("~1", "/").replace("~0", "~"))
        .collect())
}

pub fn encode_pointer_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

pub fn join_pointer(base: &str, token: &str) -> String {
    let esc = encode_pointer_token(token);
    if base.is_empty() || base == "/" {
        format!("/{esc}")
    } else {
        format!("{base}/{esc}")
    }
}

pub fn compute_preview_id(file_blake3: &str, ops: &[PatchOp]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(file_blake3.as_bytes());
    hasher.update(b"|");
    if let Ok(bytes) = serde_json::to_vec(ops) {
        hasher.update(&bytes);
    }
    let hex = hasher.finalize().to_hex().to_string();
    hex[..16].to_string()
}

pub fn friendly_label_for_pointer(pointer: &str, explicit: Option<&str>) -> String {
    if let Some(l) = explicit {
        return l.to_string();
    }
    pointer
        .rsplit('/')
        .next()
        .unwrap_or(pointer)
        .replace('_', " ")
}

pub fn preview_diffs(root: &Value, ops: &[PatchOp]) -> Result<Vec<DiffEntry>> {
    let mut diffs = Vec::with_capacity(ops.len());
    for op in ops {
        let _ = decode_pointer_tokens(op.pointer())?;
        let before = root.pointer(op.pointer());
        let after = match op {
            PatchOp::Set { value, .. } => Some(value),
            PatchOp::Remove { .. } => None,
        };
        if before == after {
            continue;
        }
        let (before_display, before_large) = match before {
            Some(v) => raw_value_info(v),
            None => ("Not set".into(), false),
        };
        let (after_display, after_large) = match after {
            Some(v) => raw_value_info(v),
            None => ("Removed".into(), false),
        };
        diffs.push(DiffEntry {
            pointer: op.pointer().to_string(),
            label: friendly_label_for_pointer(op.pointer(), op.label()),
            before_display,
            after_display,
            is_large_int: before_large || after_large,
            warning: None,
        });
    }
    Ok(diffs)
}

pub fn format_human_summary(diffs: &[DiffEntry]) -> String {
    if diffs.is_empty() {
        return "No changes".into();
    }
    let parts: Vec<String> = diffs
        .iter()
        .take(3)
        .map(|d| format!("{} {} → {}", d.label, d.before_display, d.after_display))
        .collect();
    if diffs.len() > 3 {
        format!("{} (+{} more)", parts.join(", "), diffs.len() - 3)
    } else {
        parts.join(", ")
    }
}

/// Applies patches onto an in-memory `serde_json::Value` (used for TOML/INI and keeping
/// the in-memory view in sync after surgical JSON byte patching).
pub fn apply_patches_to_value(root: &mut Value, ops: &[PatchOp]) -> Result<()> {
    for op in ops {
        let tokens = decode_pointer_tokens(op.pointer())?;
        if tokens.is_empty() {
            return Err(SavewellError::InvalidPointer(
                "Cannot replace root document directly".into(),
            ));
        }
        match op {
            PatchOp::Set { value, .. } => set_at_tokens(root, &tokens, value.clone())?,
            PatchOp::Remove { .. } => remove_at_tokens(root, &tokens)?,
        }
    }
    Ok(())
}

fn set_at_tokens(root: &mut Value, tokens: &[String], value: Value) -> Result<()> {
    let mut cursor = root;
    for (idx, token) in tokens.iter().enumerate() {
        let is_last = idx + 1 == tokens.len();
        if is_last {
            match cursor {
                Value::Object(map) => {
                    map.insert(token.clone(), value);
                    return Ok(());
                }
                Value::Array(arr) => {
                    if token == "-" {
                        arr.push(value);
                        return Ok(());
                    }
                    let i: usize = token.parse().map_err(|_| {
                        SavewellError::InvalidPointer(format!(
                            "Expected array index, got '{token}'"
                        ))
                    })?;
                    let len = arr.len();
                    if i >= len {
                        return Err(SavewellError::PointerNotFound(format!(
                            "Array index {i} out of bounds (len {len})"
                        )));
                    }
                    arr[i] = value;
                    return Ok(());
                }
                _ => {
                    return Err(SavewellError::Validation(format!(
                        "Cannot traverse into primitive at '{token}'"
                    )));
                }
            }
        } else {
            match cursor {
                Value::Object(map) => {
                    cursor = map
                        .entry(token.clone())
                        .or_insert_with(|| Value::Object(Map::new()));
                }
                Value::Array(arr) => {
                    let i: usize = token.parse().map_err(|_| {
                        SavewellError::InvalidPointer(format!(
                            "Expected array index, got '{token}'"
                        ))
                    })?;
                    let len = arr.len();
                    cursor = arr.get_mut(i).ok_or_else(|| {
                        SavewellError::PointerNotFound(format!(
                            "Array index {i} out of bounds (len {len})"
                        ))
                    })?;
                }
                _ => {
                    return Err(SavewellError::Validation(format!(
                        "Cannot traverse into primitive at '{token}'"
                    )));
                }
            }
        }
    }
    Ok(())
}

fn remove_at_tokens(root: &mut Value, tokens: &[String]) -> Result<()> {
    let mut cursor = root;
    for (idx, token) in tokens.iter().enumerate() {
        let is_last = idx + 1 == tokens.len();
        if is_last {
            match cursor {
                Value::Object(map) => {
                    map.shift_remove(token);
                    return Ok(());
                }
                Value::Array(arr) => {
                    let i: usize = token.parse().map_err(|_| {
                        SavewellError::InvalidPointer(format!(
                            "Expected array index, got '{token}'"
                        ))
                    })?;
                    let len = arr.len();
                    if i >= len {
                        return Err(SavewellError::PointerNotFound(format!(
                            "Array index {i} out of bounds (len {len})"
                        )));
                    }
                    arr.remove(i);
                    return Ok(());
                }
                _ => return Ok(()),
            }
        } else {
            match cursor {
                Value::Object(map) => {
                    let Some(next) = map.get_mut(token) else {
                        return Ok(());
                    };
                    cursor = next;
                }
                Value::Array(arr) => {
                    let i: usize = token.parse().map_err(|_| {
                        SavewellError::InvalidPointer(format!(
                            "Expected array index, got '{token}'"
                        ))
                    })?;
                    let Some(next) = arr.get_mut(i) else {
                        return Ok(());
                    };
                    cursor = next;
                }
                _ => return Ok(()),
            }
        }
    }
    Ok(())
}

pub fn parse_cli_value(raw: &str) -> Value {
    if let Ok(v) = serde_json::from_str::<Value>(raw) {
        return v;
    }
    Value::String(raw.to_string())
}
