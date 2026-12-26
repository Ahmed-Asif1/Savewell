//! Paradox Clausewitz / Jomini text-save codec (EU4, Victoria II, Stellaris, CK3, HOI4, Victoria 3).
//! Parses header fields, summary blocks, AND automatically locates the active player's
//! country / empire / ruler block deep inside 20–130 MB saves (e.g., EU4 `countries -> MOR`,
//! Victoria II `RUS={...}`, Stellaris `country -> 0`), supporting fast surgical line-level
//! value replacement that leaves all other megabytes byte-for-byte untouched.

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
        || head.contains("meta_data=")
        || (head.contains("date=") && (head.contains("player=") || head.contains("version=")))
        || (head.contains("version=") && head.contains("name=") && head.contains("date="))
}

/// Parses top-level header fields, summary blocks, AND the active player's country/empire block.
pub fn parse_clausewitz_summary(text: &str, max_header_lines: usize) -> Value {
    let mut root = Map::new();
    let mut stack: Vec<(String, Map<String, Value>)> = Vec::new();
    let mut skip_depth = 0usize;
    let mut pending_block_key: Option<String> = None;

    for line in text.lines().take(max_header_lines) {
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
            pending_block_key = None;
            continue;
        }

        // Support Victoria II style `key=\n{` where `{` appears on the next line
        if trimmed == "{" {
            if let Some(key) = pending_block_key.take() {
                if stack.len() < 3 && should_descend_header_block(&key, stack.len()) {
                    stack.push((key, Map::new()));
                } else {
                    skip_depth = 1;
                }
            } else {
                skip_depth = 1;
            }
            continue;
        }

        pending_block_key = None;

        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().trim_matches('"').to_string();
            let val_part = v.trim();
            if val_part.is_empty() {
                pending_block_key = Some(key);
                continue;
            }
            if val_part == "{" || (val_part.ends_with('{') && !val_part.contains('}')) {
                if stack.len() < 3 && should_descend_header_block(&key, stack.len()) {
                    stack.push((key, Map::new()));
                } else {
                    skip_depth = opens.saturating_sub(closes).max(1);
                }
                continue;
            } else if !val_part.contains('{') && !val_part.contains('}') {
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

    while let Some((blk_name, blk_map)) = stack.pop() {
        if !blk_map.is_empty() {
            if let Some((_, parent_map)) = stack.last_mut() {
                parent_map.entry(blk_name).or_insert(Value::Object(blk_map));
            } else {
                root.entry(blk_name).or_insert(Value::Object(blk_map));
            }
        }
    }

    // Fast deep lookup: extract the active player's country / CK3 ruler / empire block!
    if let Some(player_tag) = root
        .get("player")
        .and_then(Value::as_str)
        .map(str::to_string)
    {
        if let Some((_offset, country_map)) = extract_player_country_block(text, &player_tag) {
            if !country_map.is_empty() {
                root.insert("player_country".into(), Value::Object(country_map));
            }
        }
    } else if let Some((_offset, ruler_map)) = extract_ck3_player_ruler(text) {
        if !ruler_map.is_empty() {
            root.insert("player_ruler".into(), Value::Object(ruler_map));
        }
    } else if let Some((_offset, empire_map)) = extract_stellaris_player_empire(text) {
        if !empire_map.is_empty() {
            root.insert("player_empire".into(), Value::Object(empire_map));
        }
    }

    Value::Object(root)
}

fn should_descend_header_block(key: &str, depth: usize) -> bool {
    if depth == 0 {
        return matches!(
            key,
            "meta_data"
                | "meta_player_name"
                | "gameplaysettings"
                | "setgameplayoptions"
                | "flags"
                | "player_countries"
                | "game_rules"
                | "variables"
        );
    }
    depth < 3
}

/// Locates the byte span of the player's country block in EU4 (`countries={\n\tTAG={`)
/// or Victoria II (`\nTAG=\n{`) and parses all direct scalar fields cleanly.
fn find_player_country_span(text: &str, tag: &str) -> Option<(usize, usize)> {
    // 1. EU4 / HOI4 style: inside `countries={` -> `\n\tTAG={`
    if let Some(c_idx) = text.find("countries={") {
        let search_area = &text[c_idx..];
        for needle in [format!("\n\t{tag}={{"), format!("\r\n\t{tag}={{")] {
            if let Some(rel) = search_area.find(&needle) {
                let body_start = c_idx + rel + needle.len();
                let body_end = find_matching_brace_end(text, body_start)?;
                return Some((body_start, body_end));
            }
        }
    }

    // 2. Victoria II style: top-level `\nTAG=\n{` or `\nTAG={`
    for needle in [
        format!("\n{tag}=\r\n{{"),
        format!("\n{tag}=\n{{"),
        format!("\n{tag}={{"),
    ] {
        if let Some(pos) = text.find(&needle) {
            let body_start = pos + needle.len();
            let body_end = find_matching_brace_end(text, body_start)?;
            return Some((body_start, body_end));
        }
    }

    None
}

fn extract_player_country_block(text: &str, tag: &str) -> Option<(usize, Map<String, Value>)> {
    let (start, end) = find_player_country_span(text, tag)?;
    let slice = &text[start..end];
    let mut map = parse_direct_scalars(slice);
    // EU4 monarch power tuple: `powers={\n\t\t\t120 85 240\n\t\t}` -> adm_power, dip_power, mil_power
    if let Some((adm, dip, mil)) = parse_eu4_powers(slice) {
        map.insert("adm_power".into(), Value::Number(adm.into()));
        map.insert("dip_power".into(), Value::Number(dip.into()));
        map.insert("mil_power".into(), Value::Number(mil.into()));
    }
    Some((start, map))
}

fn find_eu4_powers_span(body: &str) -> Option<(usize, usize)> {
    let p_idx = body.find("powers={")?;
    let val_start = p_idx + "powers={".len();
    let val_end = body[val_start..].find('}')? + val_start;
    Some((val_start, val_end))
}

fn parse_eu4_powers(body: &str) -> Option<(i64, i64, i64)> {
    let (s, e) = find_eu4_powers_span(body)?;
    let nums: Vec<i64> = body[s..e]
        .split_whitespace()
        .filter_map(|t| t.parse::<i64>().ok())
        .collect();
    if nums.len() >= 3 {
        Some((nums[0], nums[1], nums[2]))
    } else {
        None
    }
}

fn patch_eu4_power_in_block(body: &str, key: &str, new_val: &Value) -> Option<String> {
    let idx = match key {
        "adm_power" => 0,
        "dip_power" => 1,
        "mil_power" => 2,
        _ => return None,
    };
    let val_i64 = new_val
        .as_i64()
        .or_else(|| new_val.as_f64().map(|f| f.round() as i64))?;
    let (s, e) = find_eu4_powers_span(body)?;
    let mut nums: Vec<i64> = body[s..e]
        .split_whitespace()
        .filter_map(|t| t.parse::<i64>().ok())
        .collect();
    if nums.len() < 3 {
        return None;
    }
    nums[idx] = val_i64;
    let orig_inner = &body[s..e];
    let replacement = if orig_inner.contains('\n') {
        format!("\n\t\t\t\t{} {} {} \n\t\t\t", nums[0], nums[1], nums[2])
    } else {
        format!(" {} {} {} ", nums[0], nums[1], nums[2])
    };
    let mut out = body.to_string();
    out.replace_range(s..e, &replacement);
    Some(out)
}

fn extract_ck3_player_char_id(text: &str) -> Option<String> {
    let pos = text.find("currently_played_characters={")?;
    let rest = &text[pos + "currently_played_characters={".len()..];
    let close = rest.find('}')?;
    rest[..close]
        .split_whitespace()
        .find(|t| t.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string)
}

fn find_ck3_player_ruler_span(text: &str) -> Option<(usize, usize)> {
    let cid = extract_ck3_player_char_id(text)?;
    let living_pos = text.find("\nliving={")?;
    let search_area = &text[living_pos..];
    for needle in [
        format!("\n\t{cid}={{"),
        format!("\r\n\t{cid}={{"),
        format!("\n{cid}={{"),
    ] {
        if let Some(rel) = search_area.find(&needle) {
            let body_start = living_pos + rel + needle.len();
            let body_end = find_matching_brace_end(text, body_start)?;
            return Some((body_start, body_end));
        }
    }
    None
}

fn extract_ck3_player_ruler(text: &str) -> Option<(usize, Map<String, Value>)> {
    let (start, end) = find_ck3_player_ruler_span(text)?;
    let slice = &text[start..end];
    let mut map = parse_direct_scalars(slice);
    if let Some(ad_pos) = slice.find("alive_data={") {
        let ad_start = ad_pos + "alive_data={".len();
        if let Some(ad_end) = find_matching_brace_end(slice, ad_start) {
            let ad_map = parse_direct_scalars(&slice[ad_start..ad_end]);
            for (k, v) in ad_map {
                map.entry(k).or_insert(v);
            }
        }
    }
    Some((start, map))
}

/// Locates Stellaris player empire (`country={ \n\t0={ ... }`) and extracts direct scalars + stockpile resources.
fn find_stellaris_player_span(text: &str) -> Option<(usize, usize)> {
    let c_idx = text.find("\ncountry={")?;
    let search_area = &text[c_idx..];
    for needle in ["\n\t0={", "\r\n\t0={"] {
        if let Some(rel) = search_area.find(needle) {
            let body_start = c_idx + rel + needle.len();
            let body_end = find_matching_brace_end(text, body_start)?;
            return Some((body_start, body_end));
        }
    }
    None
}

fn extract_stellaris_player_empire(text: &str) -> Option<(usize, Map<String, Value>)> {
    let (start, end) = find_stellaris_player_span(text)?;
    let slice = &text[start..end];
    let mut map = parse_direct_scalars(slice);

    // Also pull Stellaris stockpile resources if present inside standard_economy_module -> resources
    if let Some(econ_pos) = slice.find("standard_economy_module={") {
        let econ_slice = &slice[econ_pos..];
        if let Some(res_rel) = econ_slice.find("resources={") {
            let res_start = econ_pos + res_rel + "resources={".len();
            if let Some(res_end) = find_matching_brace_end(slice, res_start) {
                let res_map = parse_direct_scalars(&slice[res_start..res_end]);
                if !res_map.is_empty() {
                    map.insert("resources".into(), Value::Object(res_map));
                }
            }
        }
    }

    Some((start, map))
}

fn find_matching_brace_end(text: &str, body_start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = body_start;
    let mut depth = 1usize;
    let mut in_quotes = false;
    let mut prev_bs = false;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' && !prev_bs {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if b == b'{' {
                depth += 1;
            } else if b == b'}' {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
        }
        prev_bs = b == b'\\' && !prev_bs;
        i += 1;
    }
    None
}

/// Extracts all direct depth-0 `key=value` scalars from a Clausewitz block body (ignoring huge sub-blocks).
fn parse_direct_scalars(body: &str) -> Map<String, Value> {
    let mut map = Map::new();
    let mut depth = 0i32;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (opens, closes) = count_braces(trimmed);

        if depth == 0 && opens == 0 && closes == 0 {
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim().trim_matches('"').to_string();
                let val_part = v.trim();
                if !key.is_empty() && !val_part.is_empty() {
                    map.entry(key)
                        .or_insert_with(|| parse_clausewitz_scalar(val_part));
                }
            }
        }

        depth = (depth + opens as i32 - closes as i32).max(0);
    }
    map
}

/// Surgically updates edited scalar `key=value` lines in a Paradox Clausewitz save,
/// supporting header fields, nested summary blocks, AND deep `player_country` / `player_empire` fields
/// while leaving all untouched megabytes 100% byte-identical.
pub fn patch_clausewitz_ops(original: &str, ops: &[PatchOp]) -> Result<String> {
    let mut current = original.to_string();

    for op in ops {
        let PatchOp::Set { pointer, value, .. } = op else {
            continue;
        };
        if value.is_object() || value.is_array() {
            return Err(SavewellError::Validation(
                "Only scalar values can be patched directly in Paradox Clausewitz saves".into(),
            ));
        }
        let tokens = decode_pointer_tokens(pointer)?;
        if tokens.is_empty() {
            return Err(SavewellError::InvalidPointer("Empty pointer".into()));
        }

        // Fast targeted span patch for `player_country/<field>` (including EU4 monarch powers)
        if tokens[0] == "player_country" && tokens.len() == 2 {
            let player_tag = extract_header_player_tag(&current).ok_or_else(|| {
                SavewellError::PointerNotFound("Could not find player tag in save header".into())
            })?;
            let (start, end) = find_player_country_span(&current, &player_tag)
                .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
            let patched_body =
                if matches!(tokens[1].as_str(), "adm_power" | "dip_power" | "mil_power") {
                    patch_eu4_power_in_block(&current[start..end], &tokens[1], value)
                } else {
                    patch_direct_scalar_in_block(&current[start..end], &tokens[1], value)
                }
                .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
            current.replace_range(start..end, &patched_body);
            continue;
        }

        // Fast targeted span patch for CK3 `player_ruler/<field>` (direct or inside `alive_data`)
        if tokens[0] == "player_ruler" && tokens.len() == 2 {
            let (start, end) = find_ck3_player_ruler_span(&current)
                .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
            if let Some(patched_body) =
                patch_direct_scalar_in_block(&current[start..end], &tokens[1], value)
            {
                current.replace_range(start..end, &patched_body);
                continue;
            }
            let slice = &current[start..end];
            if let Some(ad_pos) = slice.find("alive_data={") {
                let abs_start = start + ad_pos + "alive_data={".len();
                let abs_end = find_matching_brace_end(&current, abs_start)
                    .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
                let patched_ad =
                    patch_direct_scalar_in_block(&current[abs_start..abs_end], &tokens[1], value)
                        .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
                current.replace_range(abs_start..abs_end, &patched_ad);
                continue;
            }
            return Err(SavewellError::PointerNotFound(pointer.clone()));
        }

        // Fast targeted span patch for `player_empire/<field>` or `player_empire/resources/<field>`
        if tokens[0] == "player_empire"
            && (tokens.len() == 2 || (tokens.len() == 3 && tokens[1] == "resources"))
        {
            let (start, end) = find_stellaris_player_span(&current)
                .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
            if tokens.len() == 2 {
                let patched_body =
                    patch_direct_scalar_in_block(&current[start..end], &tokens[1], value)
                        .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
                current.replace_range(start..end, &patched_body);
            } else {
                let slice = &current[start..end];
                let econ_pos = slice
                    .find("standard_economy_module={")
                    .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
                let res_rel = slice[econ_pos..]
                    .find("resources={")
                    .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
                let abs_start = start + econ_pos + res_rel + "resources={".len();
                let abs_end = find_matching_brace_end(&current, abs_start)
                    .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
                let patched_res =
                    patch_direct_scalar_in_block(&current[abs_start..abs_end], &tokens[2], value)
                        .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
                current.replace_range(abs_start..abs_end, &patched_res);
            }
            continue;
        }

        // General header / nested block line patch
        current = patch_general_clausewitz_path(&current, &tokens, value)
            .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;
    }

    Ok(current)
}

fn extract_header_player_tag(text: &str) -> Option<String> {
    for line in text.lines().take(200) {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("player=") {
            let tag = rest.trim().trim_matches('"');
            if !tag.is_empty() && !tag.contains('{') {
                return Some(tag.to_string());
            }
        }
    }
    None
}

fn patch_direct_scalar_in_block(body: &str, target_key: &str, new_val: &Value) -> Option<String> {
    let mut out = String::with_capacity(body.len() + 32);
    let mut depth = 0i32;
    let mut matched = false;

    for segment in body.split_inclusive('\n') {
        let trimmed = segment.trim();
        let (opens, closes) = count_braces(trimmed);

        if !matched && depth == 0 && opens == 0 && closes == 0 {
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim().trim_matches('"');
                if key == target_key {
                    let old_was_quoted = v.trim().starts_with('"');
                    let formatted = format_clausewitz_scalar(new_val, old_was_quoted);
                    let ending = line_ending(segment);
                    let indent: String = segment
                        .chars()
                        .take_while(|c| *c == ' ' || *c == '\t')
                        .collect();
                    out.push_str(&format!("{indent}{key}={formatted}{ending}"));
                    matched = true;
                    continue;
                }
            }
        }

        out.push_str(segment);
        depth = (depth + opens as i32 - closes as i32).max(0);
    }

    matched.then_some(out)
}

fn patch_general_clausewitz_path(
    original: &str,
    target_tokens: &[String],
    new_val: &Value,
) -> Option<String> {
    let mut out = String::with_capacity(original.len() + 64);
    let mut stack: Vec<String> = Vec::new();
    let mut pending_key: Option<String> = None;
    let mut matched = false;

    for segment in original.split_inclusive('\n') {
        if matched {
            out.push_str(segment);
            continue;
        }
        let trimmed = segment.trim();
        let (opens, closes) = count_braces(trimmed);

        if trimmed == "{" {
            stack.push(pending_key.take().unwrap_or_default());
            out.push_str(segment);
            continue;
        }
        pending_key = None;

        let mut replaced = false;
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().trim_matches('"');
            let val_part = v.trim();
            if val_part.is_empty() {
                pending_key = Some(key.to_string());
                out.push_str(segment);
                continue;
            }
            if val_part == "{" || (val_part.ends_with('{') && !val_part.contains('}')) {
                stack.push(key.to_string());
                out.push_str(segment);
                continue;
            } else if !val_part.contains('{') && !val_part.contains('}') {
                let mut current_path = stack.clone();
                current_path.push(key.to_string());
                if current_path == target_tokens {
                    let old_was_quoted = val_part.starts_with('"');
                    let formatted = format_clausewitz_scalar(new_val, old_was_quoted);
                    let ending = line_ending(segment);
                    let indent: String = segment
                        .chars()
                        .take_while(|c| *c == ' ' || *c == '\t')
                        .collect();
                    out.push_str(&format!("{indent}{key}={formatted}{ending}"));
                    replaced = true;
                    matched = true;
                }
            }
        }

        if !replaced {
            out.push_str(segment);
        }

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

    matched.then_some(out)
}

fn line_ending(segment: &str) -> &'static str {
    if segment.ends_with("\r\n") {
        "\r\n"
    } else if segment.ends_with('\n') {
        "\n"
    } else {
        ""
    }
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
