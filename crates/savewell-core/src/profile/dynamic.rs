//! Data-only runtime TOML game profile loader.
//! Loads curated built-in profiles PLUS any community `*.toml` profiles dropped into
//! `<app_dir>/profiles/` or `%LocalAppData%/Savewell/profiles/` with zero Rust code required.

use crate::document::SaveDocument;
use crate::smart::SmartField;
use crate::surgical::raw_value_info;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DynamicProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub process_names: Vec<String>,
    /// All listed RFC 6901 JSON Pointers must exist in the save to activate this profile.
    #[serde(default)]
    pub detect_pointers: Vec<String>,
    /// Optional pointer whose string value becomes the save's display title.
    #[serde(default)]
    pub title_pointer: Option<String>,
    #[serde(default)]
    pub fields: Vec<ProfileFieldDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileFieldDef {
    pub pointer: String,
    pub label: String,
    pub category: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
}

const BUILTIN_PROFILES_TOML: &[&str] = &[
    include_str!("../../../../profiles/europa-universalis-iv.toml"),
    include_str!("../../../../profiles/stardew-valley.toml"),
    include_str!("../../../../profiles/mad-games-tycoon-2.toml"),
    include_str!("../../../../profiles/disco-elysium.toml"),
    include_str!("../../../../profiles/crusader-kings-iii.toml"),
];

/// Loads all built-in TOML profiles plus any user-added `*.toml` profiles on disk.
pub fn load_dynamic_profiles() -> Vec<DynamicProfile> {
    #[allow(unused_mut)]
    let mut profiles: Vec<DynamicProfile> = BUILTIN_PROFILES_TOML
        .iter()
        .filter_map(|src| toml::from_str::<DynamicProfile>(src).ok())
        .collect();

    #[cfg(feature = "os")]
    {
        let mut dirs_to_scan = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                dirs_to_scan.push(dir.join("profiles"));
            }
        }
        if let Some(local) = dirs::data_local_dir() {
            dirs_to_scan.push(local.join("Savewell").join("profiles"));
        }

        for dir in dirs_to_scan {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten().take(100) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                    continue;
                }
                if let Ok(meta) = std::fs::metadata(&path) {
                    if meta.len() > 256 * 1024 {
                        continue;
                    }
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    if let Ok(prof) = toml::from_str::<DynamicProfile>(&text) {
                        if !prof.detect_pointers.is_empty() && !prof.fields.is_empty() {
                            if let Some(existing) = profiles.iter_mut().find(|p| p.id == prof.id) {
                                *existing = prof;
                            } else {
                                profiles.push(prof);
                            }
                        }
                    }
                }
            }
        }
    }

    profiles
}

/// Returns the first matching `DynamicProfile` for `doc`, if any.
pub fn match_dynamic_profile(doc: &SaveDocument) -> Option<DynamicProfile> {
    let root = doc.root().ok()?;
    for prof in load_dynamic_profiles() {
        if prof.detect_pointers.is_empty() {
            continue;
        }
        let all_match = prof
            .detect_pointers
            .iter()
            .all(|ptr| root.pointer(ptr).is_some());
        if all_match {
            return Some(prof);
        }
    }
    None
}

/// Extracts curated `SmartField`s and optional title from a matched `DynamicProfile`.
pub fn extract_profile_fields(
    doc: &SaveDocument,
    prof: &DynamicProfile,
) -> (Option<String>, Vec<SmartField>) {
    let Ok(root) = doc.root() else {
        return (None, Vec::new());
    };

    let title = prof
        .title_pointer
        .as_deref()
        .and_then(|ptr| root.pointer(ptr))
        .and_then(|v| match v {
            Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
            _ => None,
        });

    let mut out = Vec::new();
    for f in &prof.fields {
        let Some(val) = root.pointer(&f.pointer) else {
            continue;
        };
        if val.is_object() || val.is_array() {
            continue;
        }
        let (raw, is_large) = raw_value_info(val);
        let kind = match val {
            Value::String(_) => "text",
            Value::Number(_) => "number",
            Value::Bool(_) => "toggle",
            _ => continue,
        };
        out.push(SmartField {
            pointer: f.pointer.clone(),
            label: f.label.clone(),
            context: f.description.clone().or_else(|| Some(prof.name.clone())),
            category: f.category.clone(),
            value_kind: kind.to_string(),
            raw_value: raw,
            is_large_int: is_large,
            editable: !is_large,
        });
    }

    (title, out)
}

/// Persists a validated, data-only TOML profile into `%LocalAppData%\Savewell\profiles\<id>.toml`
/// so users or AI assistants (via MCP `save_profile`) can craft reusable game profiles effortlessly.
#[cfg(feature = "os")]
pub fn save_dynamic_profile(profile: &DynamicProfile) -> crate::error::Result<std::path::PathBuf> {
    let clean_id: String = profile
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if clean_id.is_empty() || clean_id.len() > 64 {
        return Err(crate::error::SavewellError::Validation(
            "Profile id must be 1..64 alphanumeric/hyphen/underscore characters".into(),
        ));
    }
    if profile.detect_pointers.is_empty() || profile.fields.is_empty() {
        return Err(crate::error::SavewellError::Validation(
            "Profile must include at least one detect_pointer and one field".into(),
        ));
    }
    let dir = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Savewell")
        .join("profiles");
    std::fs::create_dir_all(&dir).map_err(|e| crate::error::SavewellError::Io {
        path: dir.clone(),
        source: e,
    })?;
    let path = dir.join(format!("{clean_id}.toml"));
    let toml_text = toml::to_string_pretty(profile)
        .map_err(|e| crate::error::SavewellError::Serialize(e.to_string()))?;
    std::fs::write(&path, toml_text).map_err(|e| crate::error::SavewellError::Io {
        path: path.clone(),
        source: e,
    })?;
    Ok(path)
}
