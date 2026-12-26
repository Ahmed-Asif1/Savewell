//! Paradox Clausewitz / Jomini text-save codec (Victoria II, EU4, CK3, Stellaris, HOI4, Victoria 3).
//! Parses top-level fields and nested summary/gameplay/player blocks cleanly into JSON `Value`
//! while supporting nested surgical line-level value replacement on save so huge 40–130 MB
//! Paradox saves stay fast, accurate, and byte-safe.

use crate::error::{Result, SavewellError};
use crate::patch::{decode_pointer_tokens, PatchOp};
use serde_json::{Map, Value};

pub fn looks_like_clausewitz(text: &str) -> bool {
    let head = &text[..text.len().min(512)];
    head.starts_with("EU4txt")
        || head.starts_with("HOI4txt")
        || head.starts_with("CK3txt")
        || head.starts_with("VIC3txt")
        || head.starts_with("SAV01")
        || head.starts_with("CK3")
        || (head.contains("date=") && (head.contains("player=") || head.contains("version=")))
        || (head.contains("version=") && head.contains("name=") && head.contains("date="))
}

/// Parses top-level scalar key=value pairs plus nested blocks (up to depth 3, bounded line budget)
/// so meta_data, gameplaysettings, flags, player, country/empire blocks are inspectable & editable
/// without exploding memory on 130 MB Paradox saves.
pub fn parse_clausewitz_summary(text: &str, max_lines: usize) -> Value {
    let mut root = Map::new();
    let mut stack: Vec<(String, Map<String, Value>)> = Vec::new();
    let mut skip_depth = 0usize;

    for line in text.lines().take(max_lines) {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || matches!(trimmed, "EU4txt" | "HOI4txt" | "CK3txt" | "VIC3txt")
            || trimmed.starts_with("SAV01")
        {
            continue;
        }

        let (opens, closes) = count_braces(trimmed);

        if skip_depth > 0 {
            skip_depth = (skip_depth + opens).saturating_sub(closes);
            continue;
        }

        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().trim_matches('"').to_string();
            let val_part = v.trim();
            if val_part == "{" || (val_part.ends_with('{') && !val_part.contains('}')) {
                if stack.len() < 3 && should_descend_block(&key, stack.len()) {
                    stack.push((key, Map::new()));
                } else {
                    skip_depth = opens.saturating_sub(closes).max(1);
                }
                continue;
            } else if !val_part.contains('{') && !val_part.contains('}') && !val_part.is_empty() {
                let parsed = parse_clausewitz_scalar(val_part);
                if let Some((_, top_map)) = stack.last_mut() {
                    if top_map.len() < 120 {
                        top_map.entry(key).or_insert(parsed);
                    }
                } else {
                    root.entry(key).or_insert(parsed);
                }
                continue;
            }
        }

        // Handle block closings
        for _ in 0..closes.saturating_sub(opens) {
            if let Some((blk_name, blk_map)) = stack.pop() {
                if !blk_map.is_empty() {
                    if let Some((_, parent_map)) = stack.last_mut() {
                        parent_map.entry(blk_name).or_insert(Value::Object(blk_map));
                    } else {
                        root.entry(blk_name).or_insert(Value::Object(blk_map));
                    }
                }
            }
        }
    }

    // Flush any still-open partial blocks cleanly
    while let Some((blk_name, blk_map)) = stack.pop() {
        if !blk_map.is_empty() {
            if let Some((_, parent_map)) = stack.last_mut() {
                parent_map.entry(blk_name).or_insert(Value::Object(blk_map));
            } else {
                root.entry(blk_name).or_insert(Value::Object(blk_map));
            }
        }
    }

    Value::Object(root)
}

fn should_descend_block(key: &str, depth: usize) -> bool {
    if depth == 0 {
        return matches!(
            key,
            "meta_data"
                | "meta_player_name"
                | "gameplaysettings"
                | "setgameplayoptions"
                | "flags"
                | "player_countries"
                | "player"
                | "species"
                | "galaxy"
                | "game_rules"
                | "variables"
                | "countries"
                | "country"
        ) || key.len() <= 3 && key.chars().all(|c| c.is_ascii_uppercase());
    }
    depth < 3
}

/// Surgically updates edited scalar `key=value` lines at ANY depth inside a Paradox Clausewitz
/// text buffer, preserving all other megabytes byte-for-byte untouched.
pub fn patch_clausewitz_ops(original: &str, ops: &[PatchOp]) -> Result<String> {
    let mut targets: Vec<(Vec<String>, Value)> = Vec::new();
    for op in ops {
        let PatchOp::Set { pointer, value, .. } = op else {
            continue;
        };
        if value.is_object() || value.is_array() {
            return Err(SavewellError::Validation(
                "Only scalar values can be patched directly in Paradox Clausewitz saves".into(),
            ));
        }
        targets.push((decode_pointer_tokens(pointer)?, value.clone()));
    }

    let mut out = String::with_capacity(original.len() + 256);
    let mut stack: Vec<String> = Vec::new();
    let mut matched_count = 0usize;

    for segment in original.split_inclusive('\n') {
        let trimmed = segment.trim();
        let (opens, closes) = count_braces(trimmed);

        let mut replaced = false;
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().trim_matches('"');
            let val_part = v.trim();
            if val_part == "{" || (val_part.ends_with('{') && !val_part.contains('}')) {
                stack.push(key.to_string());
                out.push_str(segment);
                continue;
            } else if !val_part.contains('{') && !val_part.contains('}') {
                let mut current_path = stack.clone();
                current_path.push(key.to_string());
                if let Some((_, new_val)) = targets.iter().find(|(p, _)| p == &current_path) {
                    let old_was_quoted = val_part.starts_with('"');
                    let formatted = format_clausewitz_scalar(new_val, old_was_quoted);
                    let ending = if segment.ends_with("\r\n") {
                        "\r\n"
                    } else if segment.ends_with('\n') {
                        "\n"
                    } else {
                        ""
                    };
                    let leading_ws: String = segment
                        .chars()
                        .take_while(|c| *c == ' ' || *c == '\t')
                        .collect();
                    out.push_str(&format!("{leading_ws}{key}={formatted}{ending}"));
                    replaced = true;
                    matched_count += 1;
                }
            }
        }

        if !replaced {
            out.push_str(segment);
        }

        // Track anonymous `{` openings and `}` closings cleanly
        if opens > closes {
            for _ in 0..(opens - closes) {
                stack.push(String::new());
            }
        } else if closes > opens {
            for _ in 0..(closes - opens) {
                stack.pop();
            }
        }
    }

    if matched_count == 0 && !targets.is_empty() {
        return Err(SavewellError::PointerNotFound(
            "Target field could not be located in Clausewitz save text".into(),
        ));
    }

    Ok(out)
}

fn parse_clausewitz_scalar(raw: &str) -> Value {
    if raw == "yes" {
        return Value::Bool(true);
    }
    if raw == "no" {
        return Value::Bool(false);
    }
    if let Some(unquoted) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return Value::String(unquoted.to_string());
    }
    if let Ok(num) = raw.parse::<serde_json::Number>() {
        return Value::Number(num);
    }
    Value::String(raw.to_string())
}

fn format_clausewitz_scalar(val: &Value, quote_strings: bool) -> String {
    match val {
        Value::Bool(true) => "yes".into(),
        Value::Bool(false) => "no".into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            if quote_strings || s.contains(' ') || s.contains('.') || s.is_empty() {
                format!("\"{s}\"")
            } else {
                s.clone()
            }
        }
        _ => String::new(),
    }
}

fn count_braces(s: &str) -> (usize, usize) {
    let mut in_quotes = false;
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut prev_bs = false;
    for b in s.bytes() {
        if b == b'"' && !prev_bs {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if b == b'{' {
                opens += 1;
            } else if b == b'}' {
                closes += 1;
            }
        }
        prev_bs = b == b'\\' && !prev_bs;
    }
    (opens, closes)
}
