//! Pure-Rust Valve KeyValues / VDF codec (`.vdf`, `.acf`, Steam & Source configs).
//! Parses nested KeyValues blocks cleanly and applies surgical line-level value
//! updates on save so comments and untouched keys remain intact.

use crate::error::{Result, SavewellError};
use crate::patch::{decode_pointer_tokens, PatchOp};
use serde_json::{Map, Value};

pub fn looks_like_vdf(text: &str) -> bool {
    let mut saw_quoted_key = false;
    let mut saw_open_brace = false;
    for line in text.lines().take(30) {
        let t = line.trim();
        if t.is_empty() || t.starts_with("//") {
            continue;
        }
        if t.starts_with('"') && t.ends_with('"') && !t[1..t.len() - 1].contains('"') {
            saw_quoted_key = true;
        } else if t == "{" {
            saw_open_brace = true;
            break;
        } else {
            return false;
        }
    }
    saw_quoted_key && saw_open_brace
}

pub fn parse_vdf_to_json(text: &str) -> Result<Value> {
    let tokens = tokenize_vdf(text);
    let mut pos = 0usize;
    let map = parse_vdf_object(&tokens, &mut pos, false)?;
    Ok(Value::Object(map))
}

fn tokenize_vdf(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'{' || b == b'}' {
            out.push((b as char).to_string());
            i += 1;
            continue;
        }
        if b == b'"' {
            i += 1;
            let mut s = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    s.push(bytes[i] as char);
                    i += 1;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    let ch = text[i..].chars().next().unwrap();
                    s.push(ch);
                    i += ch.len_utf8();
                }
            }
            out.push(format!("\"{s}\""));
            continue;
        }
        // Unquoted token
        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b'{' | b'}' | b'"')
        {
            i += 1;
        }
        out.push(text[start..i].to_string());
    }
    out
}

fn strip_quotes(tok: &str) -> String {
    tok.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(tok)
        .to_string()
}

fn parse_vdf_object(
    tokens: &[String],
    pos: &mut usize,
    expect_close: bool,
) -> Result<Map<String, Value>> {
    let mut map = Map::new();
    while *pos < tokens.len() {
        if tokens[*pos] == "}" {
            if expect_close {
                *pos += 1;
                return Ok(map);
            }
            return Err(SavewellError::Parse("Unexpected '}' in VDF".into()));
        }
        let key = strip_quotes(&tokens[*pos]);
        *pos += 1;
        if *pos >= tokens.len() {
            break;
        }
        if tokens[*pos] == "{" {
            *pos += 1;
            let child = parse_vdf_object(tokens, pos, true)?;
            map.insert(key, Value::Object(child));
        } else {
            let raw = strip_quotes(&tokens[*pos]);
            *pos += 1;
            let val = if let Ok(num) = raw.parse::<serde_json::Number>() {
                Value::Number(num)
            } else {
                Value::String(raw)
            };
            map.insert(key, val);
        }
    }
    Ok(map)
}

/// Surgically updates edited leaf values inside a Valve VDF file while keeping comments & formatting.
pub fn patch_vdf_text(original: &str, ops: &[PatchOp]) -> Result<String> {
    let mut targets: Vec<(Vec<String>, String)> = Vec::new();
    for op in ops {
        let PatchOp::Set { pointer, value, .. } = op else {
            continue;
        };
        let tokens = decode_pointer_tokens(pointer)?;
        let val_str = match value {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => if *b { "1" } else { "0" }.into(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        targets.push((tokens, val_str));
    }

    let mut out = String::with_capacity(original.len() + 64);
    let mut stack: Vec<String> = Vec::new();
    let mut pending_key: Option<String> = None;

    for segment in original.split_inclusive('\n') {
        let trimmed = segment.trim();
        let ending = if segment.ends_with("\r\n") {
            "\r\n"
        } else if segment.ends_with('\n') {
            "\n"
        } else {
            ""
        };

        if trimmed == "{" {
            if let Some(k) = pending_key.take() {
                stack.push(k);
            }
            out.push_str(segment);
            continue;
        }
        if trimmed == "}" {
            stack.pop();
            pending_key = None;
            out.push_str(segment);
            continue;
        }

        let line_tokens = tokenize_vdf(trimmed);
        if line_tokens.len() == 1 && !trimmed.starts_with("//") {
            pending_key = Some(strip_quotes(&line_tokens[0]));
            out.push_str(segment);
            continue;
        }

        if line_tokens.len() == 2 && !trimmed.starts_with("//") {
            let key = strip_quotes(&line_tokens[0]);
            let mut full_path = stack.clone();
            full_path.push(key.clone());

            if let Some((_, new_val)) = targets.iter().find(|(p, _)| p == &full_path) {
                let indent: String = segment
                    .chars()
                    .take_while(|c| *c == ' ' || *c == '\t')
                    .collect();
                let escaped = new_val.replace('\\', "\\\\").replace('"', "\\\"");
                out.push_str(&format!("{indent}\"{key}\"\t\t\"{escaped}\"{ending}"));
                continue;
            }
        }

        out.push_str(segment);
    }

    Ok(out)
}
