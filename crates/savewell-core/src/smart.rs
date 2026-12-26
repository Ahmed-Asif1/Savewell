//! Deep, noise-filtered intelligent save analyzer for ANY game save.
//! Recursively explores up to depth 5 (with a fast bounded node budget),
//! filters out internal engine array counters (`Anz_*`, `*_count`, `*_len`, hashes),
//! unwraps Unity Easy Save 3 `{"__type", "value"}` wrappers, and groups genuinely
//! useful editable fields into clean Apple/Claris categories.

use crate::document::{humanize_key, SaveDocument};
use crate::patch::join_pointer;
use crate::surgical::raw_value_info;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartField {
    pub pointer: String,
    pub label: String,
    pub context: Option<String>,
    pub category: String,
    pub value_kind: String,
    pub raw_value: String,
    pub is_large_int: bool,
    pub editable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartSummary {
    pub inferred_title: String,
    pub highlights: Vec<SmartField>,
    pub categories: Vec<String>,
    pub group_count: usize,
    pub field_count: usize,
}

const KEYWORD_RULES: &[(&str, &str, i32)] = &[
    // Resources / Currency
    ("money", "Resources", 10),
    ("gold", "Resources", 10),
    ("cash", "Resources", 10),
    ("treasury", "Resources", 10),
    ("credits", "Resources", 12),
    ("balance", "Resources", 12),
    ("reserves", "Resources", 12),
    ("budget", "Resources", 14),
    ("popularity", "Stats", 18),
    ("approval", "Stats", 18),
    ("happiness", "Stats", 18),
    ("heat", "Stats", 22),
    ("tax", "Settings", 26),
    ("month", "Progress", 22),
    ("funds", "Resources", 12),
    ("wealth", "Resources", 12),
    ("silver", "Resources", 14),
    ("coins", "Resources", 14),
    ("gems", "Resources", 14),
    ("stones", "Resources", 16),
    ("energy", "Resources", 18),
    ("minerals", "Resources", 18),
    ("alloys", "Resources", 18),
    ("unity", "Resources", 18),
    ("influence", "Resources", 18),
    ("adm_power", "Resources", 14),
    ("dip_power", "Resources", 14),
    ("mil_power", "Resources", 14),
    ("dread", "Stats", 22),
    ("stress", "Stats", 22),
    ("prowess", "Stats", 22),
    ("fertility", "Stats", 24),
    ("sailors", "Resources", 18),
    ("research_points", "Resources", 16),
    ("tax_base", "Resources", 20),
    ("stability", "Stats", 18),
    ("legitimacy", "Stats", 20),
    ("leadership", "Stats", 20),
    ("plurality", "Stats", 22),
    ("diplomatic_points", "Resources", 18),
    ("army_tradition", "Stats", 22),
    ("navy_tradition", "Stats", 24),
    ("splendor", "Resources", 22),
    ("mercantilism", "Stats", 24),
    ("inflation", "Stats", 24),
    ("corruption", "Stats", 24),
    ("manpower", "Resources", 18),
    ("food", "Resources", 20),
    ("wood", "Resources", 20),
    ("mana", "Resources", 20),
    ("res_points", "Resources", 16),
    // Stats & Skills
    ("skillpoint", "Stats", 15),
    ("skill_point", "Stats", 15),
    ("health", "Stats", 16),
    ("morale", "Stats", 16),
    ("stamina", "Stats", 18),
    ("xp", "Stats", 18),
    ("experience", "Stats", 18),
    ("strength", "Stats", 20),
    ("agility", "Stats", 20),
    ("intelligence", "Stats", 20),
    ("perception", "Stats", 20),
    ("diplomacy", "Stats", 20),
    ("valor", "Stats", 20),
    ("will", "Stats", 22),
    ("luck", "Stats", 22),
    ("charm", "Stats", 22),
    ("hp", "Stats", 24),
    ("attack", "Stats", 24),
    ("defense", "Stats", 24),
    ("prestige", "Stats", 24),
    ("piety", "Stats", 24),
    ("reputation", "Stats", 24),
    ("fame", "Stats", 24),
    ("karma", "Stats", 24),
    ("renown", "Stats", 24),
    // Progress & World
    ("level", "Progress", 18),
    ("day", "Progress", 22),
    ("season", "Progress", 22),
    ("year", "Progress", 22),
    ("date", "Progress", 22),
    ("chapter", "Progress", 22),
    ("turn", "Progress", 24),
    ("stage", "Progress", 26),
    ("score", "Progress", 26),
    // Identity
    ("playername", "Identity", 12),
    ("player_name", "Identity", 12),
    ("farmname", "Identity", 12),
    ("farm_name", "Identity", 12),
    ("company", "Identity", 14),
    ("empire", "Identity", 14),
    ("colony", "Identity", 14),
    ("character", "Identity", 16),
    ("hero", "Identity", 16),
    ("player", "Identity", 26),
    ("name", "Identity", 30),
    // Settings
    ("difficulty", "Settings", 28),
    ("ironman", "Settings", 30),
    ("cheated", "Settings", 30),
    ("speed", "Settings", 32),
    ("volume", "Settings", 36),
    ("fullscreen", "Settings", 36),
    ("resolution", "Settings", 36),
    ("version", "Settings", 44),
];

const HIGH_SIGNAL_PARENTS: &[&str] = &[
    "player",
    "player_country",
    "player_ruler",
    "player_empire",
    "playercharacter",
    "character",
    "hero",
    "party",
    "partydata",
    "save_slots",
    "saves",
    "slot",
    "profile",
    "campaign",
    "city",
    "economy",
    "meta",
    "meta_data",
    "metadata",
    "data",
    "savegame",
    "globals",
    "_modelparameters",
    "modelparameters",
    "stats",
    "attributes",
    "resources",
    "skills",
    "gameplaysettings",
    "game",
    "settings",
    "world",
];

const LOW_SIGNAL_PARENTS: &[&str] = &[
    "dialogue",
    "journal",
    "tasks",
    "aquiredjournaltasks",
    "npcgames",
    "licence",
    "localization",
    "translations",
    "history",
    "log",
    "logs",
    "events",
    "choices",
    "rumors",
    "past_runs",
    "definitions",
    "catalog",
    "templates",
    "achievements",
    "statistics",
    "provinces",
    "pops",
    "sprites",
    "textures",
    "schemas",
];

fn is_internal_noise_key(lower: &str) -> bool {
    lower.starts_with("anz")
        || lower.starts_with("num_")
        || lower.starts_with("count_")
        || lower.starts_with("len_")
        || lower.starts_with("idx")
        || lower.starts_with("tmp")
        || lower.starts_with("temp_")
        || lower.starts_with("debug")
        || lower.starts_with("cache")
        || lower.ends_with("_count")
        || lower.ends_with("_len")
        || lower.ends_with("_length")
        || lower.ends_with("_size")
        || lower.ends_with("_idx")
        || lower.ends_with("guid")
        || lower.ends_with("uuid")
        || lower.ends_with("hash")
        || lower.contains("checksum")
        || lower.contains("seed")
        || lower.contains("muell")
        || lower.contains("anti_cheat")
        || lower.contains("anticheat")
        || lower.contains("copy_protect")
        || lower.contains("copyprotect")
}

/// Detects Unity Easy Save 3 wrapper objects: `{"__type": "...", "value": <inner>}`.
pub fn is_es3_wrapper(v: &Value) -> bool {
    let Some(obj) = v.as_object() else {
        return false;
    };
    obj.len() == 2 && obj.contains_key("__type") && obj.contains_key("value")
}

/// Detects Unity Easy Save 3 scalar wrapper objects: `{"__type": "...", "value": <primitive>}`.
pub fn is_es3_scalar_wrapper(v: &Value) -> bool {
    let Some(obj) = v.as_object() else {
        return false;
    };
    obj.len() == 2
        && obj.contains_key("__type")
        && obj
            .get("value")
            .is_some_and(|inner| !inner.is_object() && !inner.is_array())
}

pub fn analyze_generic_save(doc: &SaveDocument) -> SmartSummary {
    let fallback_title = doc
        .path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Save file")
        .trim_end_matches(".ntwtf")
        .replace(['_', '-'], " ");

    let Ok(root) = doc.root() else {
        return SmartSummary {
            inferred_title: fallback_title,
            highlights: Vec::new(),
            categories: Vec::new(),
            group_count: 0,
            field_count: 0,
        };
    };

    let mut group_count = 0usize;
    let mut field_count = 0usize;
    if let Some(map) = root.as_object() {
        for v in map.values() {
            if is_es3_scalar_wrapper(v) || (!v.is_object() && !v.is_array()) {
                field_count += 1;
            } else {
                group_count += 1;
            }
        }
    }

    let mut scored: Vec<(i32, SmartField)> = Vec::new();
    let mut visited = 0usize;
    walk_smart(root, "", &[], 0, &mut visited, &mut scored);

    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.label.cmp(&b.1.label)));

    let mut highlights = Vec::new();
    let mut seen_ptrs = HashSet::new();
    let mut seen_labels = HashSet::new();
    let mut inferred_title = fallback_title;
    let mut title_picked = false;

    // 1. Curated runtime TOML profile fields always take top priority with exact plain-English labels!
    if let Some(prof) = crate::profile::dynamic::match_dynamic_profile(doc) {
        let (prof_title, prof_fields) = crate::profile::dynamic::extract_profile_fields(doc, &prof);
        if let Some(t) = prof_title {
            inferred_title = t;
            title_picked = true;
        }
        for field in prof_fields {
            if seen_ptrs.insert(field.pointer.clone()) {
                seen_labels.insert(format!(
                    "{}::{}",
                    field.context.as_deref().unwrap_or(""),
                    field.label
                ));
                highlights.push(field);
            }
        }
    }

    // 2. Supplement with intelligent recursive discovery up to 24 total fields
    for (_, field) in scored {
        if highlights.len() >= 24 {
            break;
        }
        let dedup_key = format!(
            "{}::{}",
            field.context.as_deref().unwrap_or(""),
            field.label
        );
        if seen_ptrs.insert(field.pointer.clone()) && seen_labels.insert(dedup_key) {
            if !title_picked
                && field.category == "Identity"
                && field.value_kind == "text"
                && !field.raw_value.is_empty()
                && field.raw_value.len() <= 36
                && !field.raw_value.contains('/')
            {
                inferred_title = field.raw_value.clone();
                title_picked = true;
            }
            highlights.push(field);
        }
    }

    let mut categories = Vec::new();
    for cat in ["Resources", "Stats", "Progress", "Identity", "Settings"] {
        if highlights.iter().any(|h| h.category == cat) {
            categories.push(cat.to_string());
        }
    }

    SmartSummary {
        inferred_title,
        highlights,
        categories,
        group_count,
        field_count,
    }
}

fn walk_smart(
    node: &Value,
    pointer: &str,
    parents: &[String],
    depth: usize,
    visited: &mut usize,
    out: &mut Vec<(i32, SmartField)>,
) {
    if depth > 5 || *visited > 3500 {
        return;
    }
    *visited += 1;

    let Some(map) = node.as_object() else {
        return;
    };

    if depth >= 2 && map.len() > 120 {
        return;
    }

    for (k, v) in map {
        if *visited > 3500 {
            return;
        }
        let key_lower = k.to_ascii_lowercase();
        if key_lower == "__type"
            || key_lower.starts_with("xmlns")
            || is_internal_noise_key(&key_lower)
        {
            continue;
        }

        if is_es3_scalar_wrapper(v) {
            if let Some(inner) = v.get("value") {
                let target_ptr = join_pointer(&join_pointer(pointer, k), "value");
                maybe_collect(&target_ptr, k, parents, depth, inner, out);
                continue;
            }
        }

        // Smart extraction for Unity ES3 global arrays (e.g., Mad Games Tycoon 2)
        if depth == 0 && is_es3_wrapper(v) {
            if let Some(arr) = v.get("value").and_then(Value::as_array) {
                let base_ptr = join_pointer(&join_pointer(pointer, k), "value");
                if key_lower == "globals_string" {
                    if let Some(Value::String(s)) = arr.first() {
                        if !s.trim().is_empty() && s.len() <= 40 {
                            out.push((
                                8,
                                SmartField {
                                    pointer: join_pointer(&base_ptr, "0"),
                                    label: "Studio / Profile Name".into(),
                                    context: Some("Globals String #1".into()),
                                    category: "Identity".into(),
                                    value_kind: "text".into(),
                                    raw_value: s.clone(),
                                    is_large_int: false,
                                    editable: true,
                                },
                            ));
                        }
                    }
                } else if key_lower == "globals_long" {
                    if let Some(first) = arr.first().filter(|x| x.is_number()) {
                        let (raw, is_large) = raw_value_info(first);
                        if raw != "0" {
                            out.push((
                                6,
                                SmartField {
                                    pointer: join_pointer(&base_ptr, "0"),
                                    label: "Primary Funds / Cash".into(),
                                    context: Some("Globals Long #1".into()),
                                    category: "Resources".into(),
                                    value_kind: "number".into(),
                                    raw_value: raw,
                                    is_large_int: is_large,
                                    editable: !is_large,
                                },
                            ));
                        }
                    }
                } else if key_lower == "globals_int" && arr.len() > 5 {
                    if let Some(yr) = arr.get(3).and_then(Value::as_i64) {
                        if (1900..=2200).contains(&yr) {
                            out.push((
                                18,
                                SmartField {
                                    pointer: join_pointer(&base_ptr, "3"),
                                    label: "Current Year".into(),
                                    context: Some("Globals Int #4".into()),
                                    category: "Progress".into(),
                                    value_kind: "number".into(),
                                    raw_value: yr.to_string(),
                                    is_large_int: false,
                                    editable: true,
                                },
                            ));
                        }
                    }
                }
                continue;
            }
        }

        match v {
            Value::Object(sub) => {
                if LOW_SIGNAL_PARENTS.iter().any(|bad| key_lower.contains(bad)) {
                    continue;
                }
                if sub.is_empty() {
                    continue;
                }
                let mut next_parents = parents.to_vec();
                next_parents.push(k.clone());
                walk_smart(
                    v,
                    &join_pointer(pointer, k),
                    &next_parents,
                    depth + 1,
                    visited,
                    out,
                );
            }
            Value::Array(_) => {}
            _ => {
                maybe_collect(&join_pointer(pointer, k), k, parents, depth, v, out);
            }
        }
    }
}

fn maybe_collect(
    pointer: &str,
    key: &str,
    parents: &[String],
    depth: usize,
    value: &Value,
    out: &mut Vec<(i32, SmartField)>,
) {
    let (raw, is_large) = raw_value_info(value);
    if raw.is_empty() || raw.len() > 56 {
        return;
    }
    let kind = match value {
        Value::String(_) => "text",
        Value::Number(_) => "number",
        Value::Bool(_) => "toggle",
        _ => return,
    };

    let lower = key.to_ascii_lowercase();
    if is_internal_noise_key(&lower) {
        return;
    }

    let mut matched: Option<(i32, &str)> = None;
    for &(kw, cat, base_score) in KEYWORD_RULES {
        if lower == kw {
            matched = Some((base_score - 6, cat));
            break;
        } else if lower.contains(kw) {
            matched = Some((base_score, cat));
            break;
        }
    }

    let parent_bonus: i32 = if parents.iter().any(|p| {
        let pl = p.to_ascii_lowercase();
        HIGH_SIGNAL_PARENTS.iter().any(|hs| pl.contains(hs))
    }) {
        -8
    } else {
        0
    };

    let (score, category) = match matched {
        Some((s, cat)) => (s + parent_bonus + (depth as i32 * 2), cat),
        None if kind == "number" && parent_bonus < 0 && depth <= 3 => {
            (38 + (depth as i32 * 2), "Stats")
        }
        None if depth == 0 => (64, "Settings"),
        None => return,
    };

    let context = match parents {
        [.., parent, last] if last.chars().all(|c| c.is_ascii_digit()) => Some(format!(
            "{} (Row {})",
            humanize_key(parent.trim_start_matches('_')),
            last
        )),
        [.., last] => {
            let h = humanize_key(last.trim_start_matches('_'));
            if h.is_empty() || h.eq_ignore_ascii_case("SaveGame") || h.eq_ignore_ascii_case("Data")
            {
                None
            } else {
                Some(h)
            }
        }
        [] => None,
    };

    let clean_key = key.trim_start_matches('_').replace("->", " ");
    let clean_key = if parents
        .last()
        .is_some_and(|p| p.eq_ignore_ascii_case("properties"))
    {
        clean_key
            .strip_suffix("_0")
            .unwrap_or(&clean_key)
            .to_string()
    } else {
        clean_key
    };
    out.push((
        score,
        SmartField {
            pointer: pointer.to_string(),
            label: humanize_key(&clean_key),
            context,
            category: category.to_string(),
            value_kind: kind.to_string(),
            raw_value: raw,
            is_large_int: is_large,
            editable: !is_large && !lower.contains("version"),
        },
    ));
}
