//! Surgical byte-span XML save codec (`roxmltree`).
//! Supports Stardew Valley (`<SaveGame>`), RimWorld (`.rws`), Unity Linux PlayerPrefs
//! (`<unity_prefs>`), Space Engineers, Bannerlord configs, and GZIP-wrapped XML.
//! Only the exact text byte spans of edited leaf elements are spliced, leaving every
//! untouched tag, attribute, comment, and formatting byte 100% identical.

use crate::error::{Result, SavewellError};
use crate::patch::{decode_pointer_tokens, PatchOp};
use serde_json::{Map, Value};

pub fn looks_like_xml(trimmed: &str) -> bool {
    if trimmed.starts_with("<?xml") {
        return !trimmed.contains("<!DOCTYPE plist");
    }
    if trimmed.starts_with('<') && trimmed.ends_with('>') && !trimmed.starts_with("<!--") {
        return !trimmed.contains("<!DOCTYPE plist");
    }
    false
}

/// Parses an XML document into a clean JSON `Value` tree.
/// Duplicate sibling element names are disambiguated with `[idx]` keys when needed
/// so RFC 6901 JSON Pointers address every node deterministically.
pub fn parse_xml_to_json(xml_text: &str) -> Result<Value> {
    let doc = roxmltree::Document::parse(xml_text)
        .map_err(|e| SavewellError::Parse(format!("Invalid XML save: {e}")))?;
    let root = doc.root_element();
    let mut top = Map::new();
    top.insert(
        root.tag_name().name().to_string(),
        element_to_value(root, 0),
    );
    Ok(Value::Object(top))
}

fn element_to_value(node: roxmltree::Node<'_, '_>, depth: usize) -> Value {
    if depth > 14 {
        return Value::String("[deeply nested XML]".into());
    }

    let child_elements: Vec<_> = node.children().filter(|n| n.is_element()).collect();
    if child_elements.is_empty() {
        let text = node.text().unwrap_or("").trim();
        return parse_xml_scalar(text);
    }

    // Count duplicate child tag names so sibling lists (e.g. RimWorld `<li ...>`) stay addressable
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for ch in &child_elements {
        *counts.entry(ch.tag_name().name()).or_insert(0) += 1;
    }

    let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut map = Map::new();

    for ch in child_elements {
        let tag = ch.tag_name().name();
        let total = counts[tag];
        let idx = seen.entry(tag).or_insert(0);
        let key = if total == 1 {
            tag.to_string()
        } else {
            format!("{tag}[{}]", *idx)
        };
        *idx += 1;
        map.insert(key, element_to_value(ch, depth + 1));
    }

    Value::Object(map)
}

/// Surgically splices edited leaf element text spans directly inside the original XML string.
pub fn apply_surgical_xml_patches(xml_text: &str, ops: &[PatchOp]) -> Result<String> {
    let mut current = xml_text.to_string();

    for op in ops {
        let PatchOp::Set { pointer, value, .. } = op else {
            return Err(SavewellError::Validation(
                "Removing XML tags directly is disabled for safety; edit the value instead.".into(),
            ));
        };
        let tokens = decode_pointer_tokens(pointer)?;
        if tokens.is_empty() {
            return Err(SavewellError::InvalidPointer(
                "Cannot replace root XML document".into(),
            ));
        }

        let span = {
            let doc = roxmltree::Document::parse(&current)
                .map_err(|e| SavewellError::Parse(format!("Invalid XML save: {e}")))?;
            let root = doc.root_element();
            if root.tag_name().name() != tokens[0] {
                return Err(SavewellError::PointerNotFound(pointer.clone()));
            }
            let target = find_xml_node(root, &tokens[1..])
                .ok_or_else(|| SavewellError::PointerNotFound(pointer.clone()))?;

            if target.children().any(|n| n.is_element()) {
                return Err(SavewellError::Validation(format!(
                    "Cannot overwrite XML container element at {pointer}"
                )));
            }

            if let Some(text_node) = target.children().find(|n| n.is_text()) {
                text_node.range()
            } else {
                // Empty element `<Tag></Tag>` or self-closing `<Tag/>`: locate insertion span
                let r = target.range();
                let raw_elem = &current[r.clone()];
                if let Some(close_gt) = raw_elem.find('>') {
                    if raw_elem[..close_gt].ends_with('/') {
                        return Err(SavewellError::Validation(format!(
                            "Self-closing XML tag at {pointer} cannot be edited in place"
                        )));
                    }
                    let pos = r.start + close_gt + 1;
                    pos..pos
                } else {
                    return Err(SavewellError::Parse("Malformed XML tag span".into()));
                }
            }
        };

        let encoded = escape_xml_text(&json_scalar_to_xml_text(value));
        current.replace_range(span, &encoded);
    }

    // Verify the patched XML parses cleanly
    roxmltree::Document::parse(&current)
        .map_err(|e| SavewellError::Validation(format!("Post-patch XML validation failed: {e}")))?;
    Ok(current)
}

fn find_xml_node<'a, 'input>(
    mut current: roxmltree::Node<'a, 'input>,
    tokens: &[String],
) -> Option<roxmltree::Node<'a, 'input>> {
    for tok in tokens {
        let (wanted_tag, wanted_idx) = parse_indexed_tag(tok);
        let mut idx = 0usize;
        let mut found = None;
        for ch in current.children().filter(|n| n.is_element()) {
            if ch.tag_name().name() == wanted_tag {
                if idx == wanted_idx {
                    found = Some(ch);
                    break;
                }
                idx += 1;
            }
        }
        current = found?;
    }
    Some(current)
}

fn parse_indexed_tag(token: &str) -> (&str, usize) {
    if let Some(open) = token.rfind('[') {
        if let Some(num_str) = token[open + 1..].strip_suffix(']') {
            if let Ok(idx) = num_str.parse::<usize>() {
                return (&token[..open], idx);
            }
        }
    }
    (token, 0)
}

fn parse_xml_scalar(raw: &str) -> Value {
    if raw.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if raw.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    if !raw.is_empty() {
        if let Ok(num) = raw.parse::<serde_json::Number>() {
            return Value::Number(num);
        }
    }
    Value::String(raw.to_string())
}

fn json_scalar_to_xml_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}
