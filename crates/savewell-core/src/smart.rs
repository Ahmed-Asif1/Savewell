//! Deep, universal intelligent save analyzer for ANY game save.
//! Recursively explores up to depth 6 (with a fast bounded node budget),
//! transparently unwraps Unity Easy Save 3 `{"__type", "value"}` wrappers,
//! understands parent context (Player / Character / Colony / Farm / Meta / ModelParameters),
//! and categorizes the most useful editable fields into Claris-style Smart Collections.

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

/// Priority keywords mapped to plain-English Claris categories.
const KEYWORD_RULES: &[(&str, &str, i32)] = &[
    // Resources / Currency (highest usefulness for editing!)
    ("money", "Resources", 10),
    ("gold", "Resources", 10),
    ("cash", "Resources", 10),
    ("treasury", "Resources", 10),
    ("credits", "Resources", 12),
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

/// Parent containers that almost always hold the main player/world stats
const HIGH_SIGNAL_PARENTS: &[&str] = &[
    "player",
    "playercharacter",
    "character",
    "hero",
    "party",
    "partydata",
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

/// Noisy container names (quests, dialogue logs, localized string tables, NPC dumps) to skip in Smart Overview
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
    "achievements",
    "statistics",
    "provinces",
    "pops",
    "sprites",
    "textures",
];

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
    for cat in [
        "Resources",
        "Stats",
        "Progress",
        "Identity",
        "Settings",
        "General",
    ] {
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

/// Detects Unity Easy Save 3 wrapper objects: `{"__type": "...", "value": <primitive>}`.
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

    // Skip huge flat dictionaries (> 120 keys) deep inside the tree to avoid NPC/item spam
    if depth >= 2 && map.len() > 120 {
        return;
    }

    for (k, v) in map {
        if *visited > 3500 {
            return;
        }
        let key_lower = k.to_ascii_lowercase();
        if key_lower == "__type" || key_lower.starts_with("xmlns") {
            continue;
        }

        // Transparently unwrap Unity Easy Save 3 scalar wrappers: target `/k/value` directly!
        if is_es3_scalar_wrapper(v) {
            if let Some(inner) = v.get("value") {
                let target_ptr = join_pointer(&join_pointer(pointer, k), "value");
                maybe_collect(&target_ptr, k, parents, depth, inner, out);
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
            Value::Array(_) => {
                // Skip raw arrays in Smart Overview (user can browse/diff them in Field Finder or All Fields)
            }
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
    // Skip internal IDs, GUIDs, hashes, or technical keys
    if lower.ends_with("guid")
        || lower.ends_with("uuid")
        || lower.ends_with("hash")
        || lower.contains("checksum")
        || lower.contains("seed")
    {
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
        // Inside high-signal stat containers (e.g. Sir Brante `_modelParameters`, Disco `playerCharacter`),
        // surface clean numeric stats even if their name is game-specific!
        None if kind == "number" && parent_bonus < 0 && depth <= 3 => {
            (38 + (depth as i32 * 2), "Stats")
        }
        None if depth == 0 => (60, "General"),
        None => return,
    };

    let context = parents
        .last()
        .map(|p| humanize_key(p.trim_start_matches('_')))
        .filter(|c| {
            !c.is_empty() && !c.eq_ignore_ascii_case("SaveGame") && !c.eq_ignore_ascii_case("Data")
        });

    let clean_key = key.trim_start_matches('_').replace("->", " ");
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
