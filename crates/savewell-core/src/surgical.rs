//! Zero-copy surgical byte-span JSON patcher.
//!
//! Locates exact `(start..end)` byte spans for RFC 6901 JSON Pointers inside
//! strict UTF-8 JSON without re-serializing the rest of the document.
//! Every untouched byte—including `\u0027` escapes, 64-bit integer literals,
//! exact IEEE-754 float text, key order, and whitespace—remains byte-for-byte identical.

use crate::error::{Result, SavewellError};
use crate::patch::{decode_pointer_tokens, PatchOp};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocateResult {
    /// Existing JSON value at `[val_start..val_end]`, with optional enclosing
    /// entry/comma range `[remove_start..remove_end]` for removal.
    Found {
        val_start: usize,
        val_end: usize,
        remove_start: usize,
        remove_end: usize,
    },
    /// Parent object exists, and `missing_keys` (non-empty) can be inserted right
    /// before the parent object's closing `}` at `insert_pos`.
    MissingKeys {
        insert_pos: usize,
        needs_comma: bool,
        missing_keys: Vec<String>,
    },
}

/// Applies `ops` surgically onto a strict UTF-8 JSON byte buffer, replacing ONLY
/// the bytes of targeted values (or inserting omitted keys inside their parent object).
/// Returns the patched UTF-8 bytes after validating strict JSON integrity.
pub fn apply_surgical_patches(json_bytes: &[u8], ops: &[PatchOp]) -> Result<Vec<u8>> {
    apply_surgical_patches_with_mode(json_bytes, ops, false)
}

/// Applies `ops` surgically onto UTF-8 JSON bytes. When `allow_es3_nan` is true,
/// post-patch syntax verification tolerates untouched Unity Easy Save 3 `NaN`/`Infinity` tokens.
pub fn apply_surgical_patches_with_mode(
    json_bytes: &[u8],
    ops: &[PatchOp],
    allow_es3_nan: bool,
) -> Result<Vec<u8>> {
    // Reject non-UTF8 JSON up front (validates UTF-8 without mutating bytes)
    let _ = std::str::from_utf8(json_bytes)
        .map_err(|e| SavewellError::Parse(format!("Save JSON is not valid UTF-8: {e}")))?;

    let mut buf = json_bytes.to_vec();

    for op in ops {
        let tokens = decode_pointer_tokens(op.pointer())?;
        if tokens.is_empty() {
            return Err(SavewellError::InvalidPointer(
                "Cannot replace root JSON document directly".into(),
            ));
        }

        let located = locate_pointer(&buf, &tokens)?;
        match (op, located) {
            (
                PatchOp::Set { value, .. },
                LocateResult::Found {
                    val_start, val_end, ..
                },
            ) => {
                let replacement = serde_json::to_vec(value)
                    .map_err(|e| SavewellError::Serialize(e.to_string()))?;
                buf.splice(val_start..val_end, replacement);
            }
            (
                PatchOp::Set { value, .. },
                LocateResult::MissingKeys {
                    insert_pos,
                    needs_comma,
                    missing_keys,
                },
            ) => {
                let mut fragment = Vec::new();
                if needs_comma {
                    fragment.push(b',');
                }
                // Build nested `"k1":{"k2":<value>}`
                for (i, key) in missing_keys.iter().enumerate() {
                    let encoded_key = serde_json::to_vec(key)
                        .map_err(|e| SavewellError::Serialize(e.to_string()))?;
                    fragment.extend_from_slice(&encoded_key);
                    fragment.push(b':');
                    if i + 1 < missing_keys.len() {
                        fragment.push(b'{');
                    }
                }
                let encoded_val = serde_json::to_vec(value)
                    .map_err(|e| SavewellError::Serialize(e.to_string()))?;
                fragment.extend_from_slice(&encoded_val);
                if missing_keys.len() > 1 {
                    fragment.extend(std::iter::repeat_n(b'}', missing_keys.len() - 1));
                }
                buf.splice(insert_pos..insert_pos, fragment);
            }
            (
                PatchOp::Remove { .. },
                LocateResult::Found {
                    remove_start,
                    remove_end,
                    ..
                },
            ) => {
                buf.splice(remove_start..remove_end, std::iter::empty());
            }
            (PatchOp::Remove { .. }, LocateResult::MissingKeys { .. }) => {
                // Removing a key that is already omitted is a no-op
            }
        }
    }

    // Verify the resulting buffer is valid JSON (or Unity ES3 JSON when allow_es3_nan is set)
    if allow_es3_nan {
        let patched_str = std::str::from_utf8(&buf).map_err(|e| {
            SavewellError::Validation(format!("Post-patch UTF-8 check failed: {e}"))
        })?;
        let sanitized = crate::format::sanitize_es3_nan_infinity(patched_str);
        let _: serde::de::IgnoredAny = serde_json::from_str(&sanitized).map_err(|e| {
            SavewellError::Validation(format!("Post-patch ES3 JSON integrity check failed: {e}"))
        })?;
    } else {
        let _: serde::de::IgnoredAny = serde_json::from_slice(&buf).map_err(|e| {
            SavewellError::Validation(format!("Post-patch JSON integrity check failed: {e}"))
        })?;
    }

    Ok(buf)
}

/// Reads the exact raw JSON slice at a pointer (if present) without parsing the whole file.
pub fn read_raw_slice<'a>(json_bytes: &'a [u8], pointer: &str) -> Result<Option<&'a [u8]>> {
    let tokens = decode_pointer_tokens(pointer)?;
    if tokens.is_empty() {
        return Ok(Some(json_bytes));
    }
    match locate_pointer(json_bytes, &tokens)? {
        LocateResult::Found {
            val_start, val_end, ..
        } => Ok(Some(&json_bytes[val_start..val_end])),
        LocateResult::MissingKeys { .. } => Ok(None),
    }
}

/// Formats a raw JSON byte slice into a display string and flags >53-bit integers
/// so JavaScript / MCP / CLI consumers never silently round 64-bit numbers.
pub fn raw_value_info(val: &Value) -> (String, bool) {
    match val {
        Value::Number(n) => {
            let s = n.to_string();
            let is_large = is_unsafe_js_int(&s);
            (s, is_large)
        }
        Value::String(s) => (s.clone(), false),
        Value::Bool(b) => (b.to_string(), false),
        Value::Null => ("null".into(), false),
        other => (other.to_string(), false),
    }
}

pub fn is_unsafe_js_int(num_str: &str) -> bool {
    if num_str.contains('.') || num_str.contains('e') || num_str.contains('E') {
        return false;
    }
    const MAX_SAFE: i128 = 9_007_199_254_740_991;
    if let Ok(v) = num_str.parse::<i128>() {
        return !(-MAX_SAFE..=MAX_SAFE).contains(&v);
    }
    true
}

pub fn locate_pointer(bytes: &[u8], tokens: &[String]) -> Result<LocateResult> {
    let mut sc = Scanner { bytes, pos: 0 };
    sc.skip_ws();
    locate_in_value(&mut sc, tokens, 0)
}

struct Scanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Scanner<'a> {
    #[inline]
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    #[inline]
    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn read_string_span(&mut self) -> Result<(usize, usize)> {
        let start = self.pos;
        if self.peek() != Some(b'"') {
            return Err(SavewellError::Parse(format!(
                "Expected '\"' at byte {}",
                self.pos
            )));
        }
        self.pos += 1;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'\\' {
                if self.pos >= self.bytes.len() {
                    return Err(SavewellError::Parse(
                        "Unterminated escape in JSON string".into(),
                    ));
                }
                self.pos += 1;
            } else if b == b'"' {
                return Ok((start, self.pos));
            }
        }
        Err(SavewellError::Parse("Unterminated JSON string".into()))
    }

    fn read_decoded_string(&mut self) -> Result<(String, usize, usize)> {
        let (start, end) = self.read_string_span()?;
        let raw = &self.bytes[start..end];
        // Fast path: no backslash escapes -> direct UTF-8 slice
        if !raw.contains(&b'\\') {
            let s = std::str::from_utf8(&raw[1..raw.len() - 1])
                .map_err(|e| SavewellError::Parse(e.to_string()))?;
            return Ok((s.to_string(), start, end));
        }
        let s: String =
            serde_json::from_slice(raw).map_err(|e| SavewellError::Parse(e.to_string()))?;
        Ok((s, start, end))
    }

    fn skip_value(&mut self) -> Result<(usize, usize)> {
        self.skip_ws();
        let start = self.pos;
        let Some(b) = self.peek() else {
            return Err(SavewellError::Parse("Unexpected end of JSON".into()));
        };
        match b {
            b'"' => {
                let (_, end) = self.read_string_span()?;
                Ok((start, end))
            }
            b'{' => {
                self.pos += 1;
                let mut depth = 1usize;
                while self.pos < self.bytes.len() && depth > 0 {
                    match self.bytes[self.pos] {
                        b'"' => {
                            let _ = self.read_string_span()?;
                        }
                        b'{' => {
                            depth += 1;
                            self.pos += 1;
                        }
                        b'}' => {
                            depth -= 1;
                            self.pos += 1;
                        }
                        _ => self.pos += 1,
                    }
                }
                if depth != 0 {
                    return Err(SavewellError::Parse("Unterminated JSON object".into()));
                }
                Ok((start, self.pos))
            }
            b'[' => {
                self.pos += 1;
                let mut depth = 1usize;
                while self.pos < self.bytes.len() && depth > 0 {
                    match self.bytes[self.pos] {
                        b'"' => {
                            let _ = self.read_string_span()?;
                        }
                        b'[' => {
                            depth += 1;
                            self.pos += 1;
                        }
                        b']' => {
                            depth -= 1;
                            self.pos += 1;
                        }
                        _ => self.pos += 1,
                    }
                }
                if depth != 0 {
                    return Err(SavewellError::Parse("Unterminated JSON array".into()));
                }
                Ok((start, self.pos))
            }
            _ => {
                // Number, true, false, null
                while let Some(c) = self.peek() {
                    if matches!(c, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                        break;
                    }
                    self.pos += 1;
                }
                if self.pos == start {
                    return Err(SavewellError::Parse(format!(
                        "Unexpected byte {} at {}",
                        b, start
                    )));
                }
                Ok((start, self.pos))
            }
        }
    }
}

fn locate_in_value(sc: &mut Scanner<'_>, tokens: &[String], depth: usize) -> Result<LocateResult> {
    sc.skip_ws();
    let target = &tokens[depth];
    let is_last = depth + 1 == tokens.len();

    match sc.peek() {
        Some(b'{') => {
            sc.pos += 1;
            sc.skip_ws();
            if sc.peek() == Some(b'}') {
                return Ok(LocateResult::MissingKeys {
                    insert_pos: sc.pos,
                    needs_comma: false,
                    missing_keys: tokens[depth..].to_vec(),
                });
            }

            let mut entry_index = 0usize;
            let mut prev_comma_pos: Option<usize> = None;

            loop {
                sc.skip_ws();
                let entry_start = sc.pos;
                let (key, _, _) = sc.read_decoded_string()?;
                sc.skip_ws();
                if sc.peek() != Some(b':') {
                    return Err(SavewellError::Parse(format!(
                        "Expected ':' after key '{key}' at byte {}",
                        sc.pos
                    )));
                }
                sc.pos += 1;
                sc.skip_ws();

                if key == *target {
                    if is_last {
                        let (val_start, val_end) = sc.skip_value()?;
                        sc.skip_ws();
                        let (remove_start, remove_end) = if sc.peek() == Some(b',') {
                            // Remove entry plus its trailing comma
                            (entry_start, sc.pos + 1)
                        } else if let Some(cpos) = prev_comma_pos {
                            // Last entry: remove preceding comma through end of value
                            (cpos, val_end)
                        } else {
                            // Only entry in object
                            (entry_start, val_end)
                        };
                        return Ok(LocateResult::Found {
                            val_start,
                            val_end,
                            remove_start,
                            remove_end,
                        });
                    } else {
                        return locate_in_value(sc, tokens, depth + 1);
                    }
                } else {
                    let _ = sc.skip_value()?;
                }

                sc.skip_ws();
                entry_index += 1;
                match sc.peek() {
                    Some(b',') => {
                        prev_comma_pos = Some(sc.pos);
                        sc.pos += 1;
                    }
                    Some(b'}') => {
                        return Ok(LocateResult::MissingKeys {
                            insert_pos: sc.pos,
                            needs_comma: entry_index > 0,
                            missing_keys: tokens[depth..].to_vec(),
                        });
                    }
                    other => {
                        return Err(SavewellError::Parse(format!(
                            "Expected ',' or '}}' at byte {}, found {:?}",
                            sc.pos, other
                        )));
                    }
                }
            }
        }
        Some(b'[') => {
            let wanted: usize = target.parse().map_err(|_| {
                SavewellError::InvalidPointer(format!("Expected array index, got '{target}'"))
            })?;
            sc.pos += 1;
            sc.skip_ws();
            if sc.peek() == Some(b']') {
                return Err(SavewellError::PointerNotFound(format!(
                    "Array index {wanted} out of bounds (empty array)"
                )));
            }

            let mut idx = 0usize;
            let mut prev_comma_pos: Option<usize> = None;

            loop {
                sc.skip_ws();
                let elem_start = sc.pos;
                if idx == wanted {
                    if is_last {
                        let (val_start, val_end) = sc.skip_value()?;
                        sc.skip_ws();
                        let (remove_start, remove_end) = if sc.peek() == Some(b',') {
                            (elem_start, sc.pos + 1)
                        } else if let Some(cpos) = prev_comma_pos {
                            (cpos, val_end)
                        } else {
                            (elem_start, val_end)
                        };
                        return Ok(LocateResult::Found {
                            val_start,
                            val_end,
                            remove_start,
                            remove_end,
                        });
                    } else {
                        return locate_in_value(sc, tokens, depth + 1);
                    }
                } else {
                    let _ = sc.skip_value()?;
                }

                sc.skip_ws();
                idx += 1;
                match sc.peek() {
                    Some(b',') => {
                        prev_comma_pos = Some(sc.pos);
                        sc.pos += 1;
                    }
                    Some(b']') => {
                        return Err(SavewellError::PointerNotFound(format!(
                            "Array index {wanted} out of bounds (len {idx})"
                        )));
                    }
                    other => {
                        return Err(SavewellError::Parse(format!(
                            "Expected ',' or ']' at byte {}, found {:?}",
                            sc.pos, other
                        )));
                    }
                }
            }
        }
        _ => Err(SavewellError::Validation(format!(
            "Cannot traverse into non-container at '{target}'"
        ))),
    }
}
