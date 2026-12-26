#[cfg(feature = "os")]
use crate::backup::{atomic_write_verified, blake3_hex, create_backup, BackupEntry};
use crate::error::{Result, SavewellError};
use crate::format::{
    clausewitz::patch_clausewitz_ops, decode_bytes, encode_value, patch_ini_text,
    replace_zip_entry, vdf::patch_vdf_text, wrap_raw_json, xml::apply_surgical_xml_patches,
    FormatKind, ZipContext,
};
#[cfg(feature = "os")]
use crate::guard::detect_running_process;
use crate::patch::{
    apply_patches_to_value, compute_preview_id, decode_pointer_tokens, format_human_summary,
    friendly_label_for_pointer, join_pointer, DiffEntry, PatchOp, PatchPreview,
};
use crate::profile::{detect_profile_from_bytes, detect_profile_from_value, ProfileId};
use crate::surgical::{apply_surgical_patches_with_mode, raw_value_info, read_raw_slice};
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(feature = "os")]
use std::fs;
#[cfg(feature = "os")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveMetadata {
    pub path: PathBuf,
    pub file_name: String,
    pub format: FormatKind,
    pub format_label: String,
    pub technical_format: String,
    pub profile: ProfileId,
    pub profile_label: String,
    pub size_bytes: u64,
    pub blake3: String,
    pub read_only_reason: Option<String>,
    pub game_running: bool,
    pub running_process_name: Option<String>,
    pub top_level_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeNodeSummary {
    pub key: String,
    pub label: String,
    pub pointer: String,
    pub value_kind: String,
    pub preview: String,
    pub raw_value: Option<String>,
    pub is_large_int: bool,
    pub child_count: Option<usize>,
    pub editable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub pointer: String,
    pub key: String,
    pub label: String,
    pub value_kind: String,
    pub preview: String,
    pub raw_value: Option<String>,
    pub is_large_int: bool,
}

#[cfg(feature = "os")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitResult {
    pub backup: BackupEntry,
    pub diffs: Vec<DiffEntry>,
    pub plain_summary: String,
    pub new_blake3: String,
    pub new_size_bytes: u64,
    pub surgical_byte_exact: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CommitOptions {
    pub preview_id: Option<String>,
    pub force_if_running: bool,
    pub allow_unknown_version: bool,
    pub note: Option<String>,
}

pub struct SaveDocument {
    pub path: PathBuf,
    pub format: FormatKind,
    pub pretty: bool,
    pub profile: ProfileId,
    pub size_bytes: u64,
    pub blake3: String,
    pub raw_json: Option<Vec<u8>>,
    pub raw_text: Option<String>,
    pub raw_binary: Option<Vec<u8>>,
    pub zip_ctx: Option<ZipContext>,
    /// Lazily parsed full JSON DOM — untouched on fast zero-copy opens/edits of huge saves!
    lazy_root: OnceLock<Value>,
}

/// Encoded patch output: `(encoded_file_bytes, updated_raw_json, updated_raw_text, surgical_used)`.
pub type EncodedPatch = (Vec<u8>, Option<Vec<u8>>, Option<String>, bool);

impl SaveDocument {
    /// Pure in-memory decode (WASM-compatible). Keeps JSON saves zero-copy until needed.
    pub fn from_bytes(path: PathBuf, bytes: &[u8]) -> Result<Self> {
        let hash = blake3::hash(bytes).to_hex().to_string();
        let size_bytes = bytes.len() as u64;
        let decoded = decode_bytes(bytes, &path)?;

        let profile = if let Some(raw) = &decoded.raw_json {
            detect_profile_from_bytes(raw)
        } else if let Some(val) = &decoded.value {
            detect_profile_from_value(val)
        } else {
            ProfileId::Generic
        };

        let lazy_root = OnceLock::new();
        if let Some(val) = decoded.value {
            let _ = lazy_root.set(val);
        }

        Ok(Self {
            path,
            format: decoded.format,
            pretty: decoded.pretty,
            profile,
            size_bytes,
            blake3: hash,
            raw_json: decoded.raw_json,
            raw_text: decoded.raw_text,
            raw_binary: decoded.raw_binary,
            zip_ctx: decoded.zip_ctx,
            lazy_root,
        })
    }

    #[cfg(feature = "os")]
    pub fn open(path: &Path) -> Result<Self> {
        let meta = fs::metadata(path).map_err(|e| SavewellError::Io {
            path: path.to_path_buf(),
            source: e,
        })?;
        if meta.len() > crate::format::MAX_DECOMPRESSED_BYTES {
            return Err(SavewellError::Validation(
                "Save file exceeds safe size limit (256 MB)".into(),
            ));
        }
        let bytes = fs::read(path).map_err(|e| SavewellError::Io {
            path: path.to_path_buf(),
            source: e,
        })?;
        Self::from_bytes(path.to_path_buf(), &bytes)
    }

    /// Parses the full JSON tree on demand (cached). Only called for generic explorer / compare / export.
    pub fn root(&self) -> Result<&Value> {
        if let Some(v) = self.lazy_root.get() {
            return Ok(v);
        }
        let raw = self
            .raw_json
            .as_ref()
            .ok_or_else(|| SavewellError::Parse("Save document has no backing data".into()))?;
        let parsed: Value = serde_json::from_slice(raw)
            .map_err(|e| SavewellError::Parse(format!("Invalid strict JSON: {e}")))?;
        let _ = self.lazy_root.set(parsed);
        Ok(self.lazy_root.get().expect("just set"))
    }

    /// Fast zero-copy field read: parses ONLY the targeted value slice without decoding the rest of the file!
    pub fn get_value(&self, pointer: &str) -> Result<Option<Value>> {
        if let Some(v) = self.lazy_root.get() {
            if pointer.is_empty() || pointer == "/" {
                return Ok(Some(v.clone()));
            }
            return Ok(v.pointer(pointer).cloned());
        }
        if let Some(raw) = &self.raw_json {
            let Some(slice) = read_raw_slice(raw, pointer)? else {
                return Ok(None);
            };
            let parsed: Value = serde_json::from_slice(slice).map_err(|e| {
                SavewellError::Parse(format!("Value parse error at {pointer}: {e}"))
            })?;
            return Ok(Some(parsed));
        }
        Ok(None)
    }

    pub fn read_only_reason(&self) -> Option<String> {
        if self.profile == ProfileId::AscensionSandbox {
            if let Ok(Some(ver_val)) = self.get_value("/Version") {
                if let Some(ver) = ver_val.as_i64() {
                    if !crate::profile::ascension::SUPPORTED_VERSIONS.contains(&ver) {
                        return Some(format!(
                            "Save version {ver} is newer than tested version 40; opened read-only for safety."
                        ));
                    }
                }
            }
        }
        None
    }

    pub fn metadata(&self) -> SaveMetadata {
        let top_level_keys = if let Some(v) = self.lazy_root.get() {
            match v {
                Value::Object(m) => m.keys().take(60).cloned().collect(),
                _ => Vec::new(),
            }
        } else {
            Vec::new()
        };

        let file_name = self
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        let dyn_prof = if self.profile == ProfileId::Generic {
            crate::profile::dynamic::match_dynamic_profile(self)
        } else {
            None
        };

        let profile_label = dyn_prof
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| self.profile.display_name().to_string());

        #[cfg(feature = "os")]
        let running_process_name = {
            if let Some(ref p) = dyn_prof {
                let refs: Vec<&str> = p.process_names.iter().map(String::as_str).collect();
                detect_running_process(&refs)
            } else {
                detect_running_process(self.profile.process_names())
            }
        };
        #[cfg(not(feature = "os"))]
        let running_process_name: Option<String> = None;

        SaveMetadata {
            path: self.path.clone(),
            file_name,
            format: self.format,
            format_label: self.format.display_name().to_string(),
            technical_format: self.format.technical_name().to_string(),
            profile: self.profile,
            profile_label,
            size_bytes: self.size_bytes,
            blake3: self.blake3.clone(),
            read_only_reason: self.read_only_reason(),
            game_running: running_process_name.is_some(),
            running_process_name,
            top_level_keys,
        }
    }

    pub fn list_children(
        &self,
        pointer: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<TreeNodeSummary>> {
        let root = self.root()?;
        let mut node = if pointer.is_empty() || pointer == "/" {
            root
        } else {
            root.pointer(pointer)
                .ok_or_else(|| SavewellError::PointerNotFound(pointer.to_string()))?
        };

        let mut base = if pointer == "/" {
            String::new()
        } else {
            pointer.to_string()
        };

        // Transparently step inside Unity ES3 `{"__type": ..., "value": [...]}` wrapper when opened
        if crate::smart::is_es3_wrapper(node) {
            if let Some(inner) = node.get("value") {
                if inner.is_object() || inner.is_array() {
                    node = inner;
                    base = join_pointer(&base, "value");
                }
            }
        }

        let mut scalars = Vec::new();
        let mut containers = Vec::new();

        match node {
            Value::Object(map) => {
                for (k, v) in map.iter().skip(offset).take(limit) {
                    let summary = summarize_node(k, &join_pointer(&base, k), v);
                    if summary.child_count.is_some() {
                        containers.push(summary);
                    } else {
                        scalars.push(summary);
                    }
                }
            }
            Value::Array(arr) => {
                for (i, v) in arr.iter().enumerate().skip(offset).take(limit) {
                    let key = i.to_string();
                    scalars.push(summarize_node(&key, &join_pointer(&base, &key), v));
                }
            }
            _ => {}
        }

        scalars.extend(containers);
        Ok(scalars)
    }

    pub fn search(&self, query: &str, max_results: usize) -> Result<Vec<SearchHit>> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let root = self.root()?;
        let mut hits = Vec::new();
        search_recursive(root, "", "", &q, max_results, &mut hits);
        Ok(hits)
    }

    pub fn expand_ops(&self, ops: &[PatchOp]) -> Vec<PatchOp> {
        if self.profile == ProfileId::AscensionSandbox {
            crate::profile::ascension::expand_synced_ops(self, ops)
        } else {
            ops.to_vec()
        }
    }

    /// Zero-copy preview: reads ONLY the edited paths via `get_value` (sub-20ms even on 58 MB saves!).
    pub fn preview(&self, ops: &[PatchOp]) -> Result<PatchPreview> {
        let expanded = self.expand_ops(ops);
        let mut diffs = Vec::with_capacity(expanded.len());
        for op in &expanded {
            let _ = decode_pointer_tokens(op.pointer())?;
            let before = self.get_value(op.pointer())?;
            let after = match op {
                PatchOp::Set { value, .. } => Some(value.clone()),
                PatchOp::Remove { .. } => None,
            };
            if before == after {
                continue;
            }
            let (before_display, before_large) = match &before {
                Some(v) => raw_value_info(v),
                None => ("Not set".into(), false),
            };
            let (after_display, after_large) = match &after {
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

        if self.profile == ProfileId::AscensionSandbox {
            crate::profile::ascension::annotate_warnings(&mut diffs);
        }
        let preview_id = compute_preview_id(&self.blake3, ops);
        let plain_summary = format_human_summary(&diffs);

        #[cfg(feature = "os")]
        let running_process_name = detect_running_process(self.profile.process_names());
        #[cfg(not(feature = "os"))]
        let running_process_name: Option<String> = None;

        Ok(PatchPreview {
            preview_id,
            file_blake3: self.blake3.clone(),
            game_running: running_process_name.is_some(),
            running_process_name,
            read_only_reason: self.read_only_reason(),
            diffs,
            plain_summary,
        })
    }

    /// Pure in-memory surgical encoding (WASM-compatible, zero DOM parse on JSON saves!).
    pub fn encode_patched_bytes(&self, expanded_ops: &[PatchOp]) -> Result<EncodedPatch> {
        if self.format.supports_surgical_json() {
            if let Some(raw) = &self.raw_json {
                let allow_es3 = self.format == FormatKind::UnityEs3Json;
                let patched_raw = apply_surgical_patches_with_mode(raw, expanded_ops, allow_es3)?;
                if self.format == FormatKind::ZipJson {
                    let ctx = self.zip_ctx.as_ref().ok_or_else(|| {
                        SavewellError::Serialize("Missing ZIP archive context".into())
                    })?;
                    let rebuilt = replace_zip_entry(ctx, &patched_raw)?;
                    return Ok((rebuilt, Some(patched_raw), None, true));
                }
                let wrapped = wrap_raw_json(&patched_raw, self.format)?;
                return Ok((wrapped, Some(patched_raw), None, true));
            }
        }
        if matches!(
            self.format,
            FormatKind::Clausewitz | FormatKind::ZipClausewitz
        ) {
            let orig_text = self
                .raw_text
                .as_deref()
                .ok_or_else(|| SavewellError::Serialize("Missing Clausewitz source text".into()))?;
            let patched_text = patch_clausewitz_ops(orig_text, expanded_ops)?;
            if self.format == FormatKind::ZipClausewitz {
                let ctx = self.zip_ctx.as_ref().ok_or_else(|| {
                    SavewellError::Serialize("Missing ZIP archive context".into())
                })?;
                let rebuilt = replace_zip_entry(ctx, patched_text.as_bytes())?;
                return Ok((rebuilt, None, Some(patched_text), true));
            }
            return Ok((
                patched_text.as_bytes().to_vec(),
                None,
                Some(patched_text),
                true,
            ));
        }

        if matches!(self.format, FormatKind::Xml | FormatKind::GzipXml) {
            let orig_text = self
                .raw_text
                .as_deref()
                .ok_or_else(|| SavewellError::Serialize("Missing XML source text".into()))?;
            let patched_xml = apply_surgical_xml_patches(orig_text, expanded_ops)?;
            if self.format == FormatKind::GzipXml {
                let wrapped = wrap_raw_json(patched_xml.as_bytes(), FormatKind::GzipJson)?;
                return Ok((wrapped, None, Some(patched_xml), true));
            }
            return Ok((
                patched_xml.as_bytes().to_vec(),
                None,
                Some(patched_xml),
                true,
            ));
        }

        if self.format == FormatKind::Vdf {
            let orig_text = self
                .raw_text
                .as_deref()
                .ok_or_else(|| SavewellError::Serialize("Missing VDF source text".into()))?;
            let patched_vdf = patch_vdf_text(orig_text, expanded_ops)?;
            return Ok((
                patched_vdf.as_bytes().to_vec(),
                None,
                Some(patched_vdf),
                true,
            ));
        }

        if self.format == FormatKind::Ini {
            if let Some(orig_text) = self.raw_text.as_deref() {
                let patched_ini = patch_ini_text(orig_text, expanded_ops)?;
                return Ok((
                    patched_ini.as_bytes().to_vec(),
                    None,
                    Some(patched_ini),
                    true,
                ));
            }
        }

        #[cfg(feature = "os")]
        if self.format == FormatKind::Sqlite {
            let orig_db = self
                .raw_binary
                .as_deref()
                .ok_or_else(|| SavewellError::Serialize("Missing SQLite binary buffer".into()))?;
            let patched_db = crate::format::sqlite::patch_sqlite_bytes(orig_db, expanded_ops)?;
            return Ok((patched_db, None, None, true));
        }

        let mut cloned = self.root()?.clone();
        apply_patches_to_value(&mut cloned, expanded_ops)?;

        let encoded = encode_value(&cloned, self.format, self.pretty)?;
        Ok((encoded, None, None, false))
    }

    #[cfg(feature = "os")]
    pub fn commit(&mut self, ops: &[PatchOp], opts: CommitOptions) -> Result<CommitResult> {
        if !opts.allow_unknown_version && self.profile == ProfileId::AscensionSandbox {
            if let Ok(Some(v)) = self.get_value("/Version") {
                if let Some(ver) = v.as_i64() {
                    if !crate::profile::ascension::SUPPORTED_VERSIONS.contains(&ver) {
                        return Err(SavewellError::UnsupportedVersion { version: ver });
                    }
                }
            }
        }

        if !opts.force_if_running {
            let running = if self.profile == ProfileId::Generic {
                crate::profile::dynamic::match_dynamic_profile(self).and_then(|p| {
                    let refs: Vec<&str> = p.process_names.iter().map(String::as_str).collect();
                    detect_running_process(&refs)
                })
            } else {
                detect_running_process(self.profile.process_names())
            };
            if let Some(proc_name) = running {
                return Err(SavewellError::GameRunning(proc_name));
            }
        }

        let disk_bytes = fs::read(&self.path).map_err(|e| SavewellError::Io {
            path: self.path.clone(),
            source: e,
        })?;
        let current_disk_hash = blake3_hex(&disk_bytes);
        if current_disk_hash != self.blake3 {
            return Err(SavewellError::StalePreview);
        }
        let expected_preview_id = compute_preview_id(&current_disk_hash, ops);
        if let Some(given_id) = &opts.preview_id {
            if given_id != &expected_preview_id {
                return Err(SavewellError::StalePreview);
            }
        }

        let preview = self.preview(ops)?;
        if preview.diffs.is_empty() {
            return Err(SavewellError::Validation("No changes to save".into()));
        }

        let backup = create_backup(&self.path, &preview.plain_summary, opts.note.as_deref())?;

        let expanded = self.expand_ops(ops);
        let (encoded, new_raw, new_text, surgical_used) = self.encode_patched_bytes(&expanded)?;
        atomic_write_verified(&self.path, &encoded, self.format)?;

        // Update cached DOM only if it had already been parsed; otherwise stay fast & lazy
        if let Some(existing) = self.lazy_root.get_mut() {
            let _ = apply_patches_to_value(existing, &expanded);
        }
        self.raw_json = new_raw;
        if let Some(t) = new_text {
            self.raw_text = Some(t);
        }
        if self.format == FormatKind::Sqlite {
            self.raw_binary = Some(encoded.clone());
        }
        self.blake3 = blake3_hex(&encoded);
        self.size_bytes = encoded.len() as u64;

        Ok(CommitResult {
            backup,
            diffs: preview.diffs,
            plain_summary: preview.plain_summary,
            new_blake3: self.blake3.clone(),
            new_size_bytes: self.size_bytes,
            surgical_byte_exact: surgical_used,
        })
    }

    pub fn export_pretty_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self.root()?)
            .map_err(|e| SavewellError::Serialize(e.to_string()))
    }
}

pub fn humanize_key(key: &str) -> String {
    if key.chars().all(|c| c.is_ascii_digit()) {
        return format!("Item #{}", key.parse::<usize>().map(|n| n + 1).unwrap_or(1));
    }
    let mut out = String::with_capacity(key.len() + 4);
    let chars: Vec<char> = key.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' || c == '-' {
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
            continue;
        }
        if i > 0 && c.is_uppercase() && chars[i - 1].is_lowercase() {
            out.push(' ');
        }
        if out.is_empty() || out.ends_with(' ') {
            for uc in c.to_uppercase() {
                out.push(uc);
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn summarize_node(key: &str, pointer: &str, value: &Value) -> TreeNodeSummary {
    // Transparently unwrap Unity Easy Save 3 `{"__type": ..., "value": <inner>}` wrappers (both scalar & array/object)!
    if crate::smart::is_es3_wrapper(value) {
        if let Some(inner) = value.get("value") {
            let unwrapped_ptr = join_pointer(pointer, "value");
            return summarize_node(key, &unwrapped_ptr, inner);
        }
    }

    let label = humanize_key(key.trim_start_matches('_').replace("->", " ").as_str());
    match value {
        Value::Object(m) => TreeNodeSummary {
            key: key.to_string(),
            label,
            pointer: pointer.to_string(),
            value_kind: "group".into(),
            preview: format!("{} settings", m.len()),
            raw_value: None,
            is_large_int: false,
            child_count: Some(m.len()),
            editable: false,
        },
        Value::Array(a) => TreeNodeSummary {
            key: key.to_string(),
            label,
            pointer: pointer.to_string(),
            value_kind: "list".into(),
            preview: format!("{} items", a.len()),
            raw_value: None,
            is_large_int: false,
            child_count: Some(a.len()),
            editable: false,
        },
        _ => {
            let (raw, is_large) = raw_value_info(value);
            let kind = match value {
                Value::String(_) => "text",
                Value::Number(_) => "number",
                Value::Bool(_) => "toggle",
                Value::Null => "empty",
                _ => "value",
            };
            TreeNodeSummary {
                key: key.to_string(),
                label,
                pointer: pointer.to_string(),
                value_kind: kind.into(),
                preview: truncate(&raw, 90),
                raw_value: Some(raw),
                is_large_int: is_large,
                child_count: None,
                editable: !is_large,
            }
        }
    }
}

fn search_recursive(
    node: &Value,
    pointer: &str,
    key: &str,
    query: &str,
    max_results: usize,
    hits: &mut Vec<SearchHit>,
) {
    if hits.len() >= max_results {
        return;
    }

    let key_matches = !key.is_empty() && key.to_ascii_lowercase().contains(query);

    match node {
        Value::Object(map) => {
            if key_matches {
                hits.push(SearchHit {
                    pointer: pointer.to_string(),
                    key: key.to_string(),
                    label: humanize_key(key),
                    value_kind: "group".into(),
                    preview: format!("{} settings", map.len()),
                    raw_value: None,
                    is_large_int: false,
                });
            }
            for (k, v) in map {
                if hits.len() >= max_results {
                    return;
                }
                search_recursive(v, &join_pointer(pointer, k), k, query, max_results, hits);
            }
        }
        Value::Array(arr) => {
            if key_matches {
                hits.push(SearchHit {
                    pointer: pointer.to_string(),
                    key: key.to_string(),
                    label: humanize_key(key),
                    value_kind: "list".into(),
                    preview: format!("{} items", arr.len()),
                    raw_value: None,
                    is_large_int: false,
                });
            }
            for (i, v) in arr.iter().enumerate() {
                if hits.len() >= max_results {
                    return;
                }
                let idx = i.to_string();
                search_recursive(
                    v,
                    &join_pointer(pointer, &idx),
                    &idx,
                    query,
                    max_results,
                    hits,
                );
            }
        }
        _ => {
            let (raw, is_large) = raw_value_info(node);
            if key_matches || raw.to_ascii_lowercase().contains(query) {
                let kind = match node {
                    Value::String(_) => "text",
                    Value::Number(_) => "number",
                    Value::Bool(_) => "toggle",
                    Value::Null => "empty",
                    _ => "value",
                };
                hits.push(SearchHit {
                    pointer: pointer.to_string(),
                    key: key.to_string(),
                    label: humanize_key(key),
                    value_kind: kind.into(),
                    preview: truncate(&raw, 90),
                    raw_value: Some(raw),
                    is_large_int: is_large,
                });
            }
        }
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}
