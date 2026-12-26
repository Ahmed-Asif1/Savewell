//! Pure-Rust Named Binary Tag (NBT) codec (`fastnbt`) for Minecraft (`level.dat`,
//! `playerdata/*.dat`) and voxel indie games. Supports GZIP-NBT, Zlib-NBT, and raw NBT.
//! Converts explicitly between `serde_json::Value` and `fastnbt::Value` so
//! `serde_json`'s `arbitrary_precision` feature never leaks wrapper structs into NBT.

use crate::error::{Result, SavewellError};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Checks if unpacked bytes begin with a valid NBT root `TAG_Compound` (0x0A)
/// followed by a plausible UTF-8 root name length (<= 64 bytes).
pub fn looks_like_nbt_compound(bytes: &[u8]) -> bool {
    if bytes.len() < 4 || bytes[0] != 0x0A {
        return false;
    }
    let name_len = u16::from_be_bytes([bytes[1], bytes[2]]) as usize;
    name_len <= 64 && bytes.len() > 3 + name_len
}

pub fn decode_nbt_to_json(bytes: &[u8]) -> Result<Value> {
    let nbt: fastnbt::Value = fastnbt::from_bytes(bytes)
        .map_err(|e| SavewellError::Parse(format!("Invalid NBT save: {e}")))?;
    Ok(nbt_to_json(nbt))
}

pub fn encode_json_to_nbt(value: &Value) -> Result<Vec<u8>> {
    let nbt = json_to_nbt(value);
    fastnbt::to_bytes(&nbt).map_err(|e| SavewellError::Serialize(format!("NBT encode error: {e}")))
}

fn nbt_to_json(v: fastnbt::Value) -> Value {
    match v {
        fastnbt::Value::Byte(b) => Value::Number((b as i64).into()),
        fastnbt::Value::Short(s) => Value::Number((s as i64).into()),
        fastnbt::Value::Int(i) => Value::Number((i as i64).into()),
        fastnbt::Value::Long(l) => Value::Number(l.into()),
        fastnbt::Value::Float(f) => serde_json::Number::from_f64(f as f64)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        fastnbt::Value::Double(d) => serde_json::Number::from_f64(d)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        fastnbt::Value::String(s) => Value::String(s),
        fastnbt::Value::ByteArray(arr) => Value::Array(
            arr.iter()
                .map(|&b| Value::Number((b as i64).into()))
                .collect(),
        ),
        fastnbt::Value::IntArray(arr) => Value::Array(
            arr.iter()
                .map(|&i| Value::Number((i as i64).into()))
                .collect(),
        ),
        fastnbt::Value::LongArray(arr) => {
            Value::Array(arr.iter().map(|&l| Value::Number(l.into())).collect())
        }
        fastnbt::Value::List(list) => Value::Array(list.into_iter().map(nbt_to_json).collect()),
        fastnbt::Value::Compound(map) => {
            let mut out = Map::new();
            for (k, val) in map {
                out.insert(k, nbt_to_json(val));
            }
            Value::Object(out)
        }
    }
}

fn json_to_nbt(v: &Value) -> fastnbt::Value {
    match v {
        Value::Null => fastnbt::Value::Byte(0),
        Value::Bool(b) => fastnbt::Value::Byte(if *b { 1 } else { 0 }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                if let Ok(i32_val) = i32::try_from(i) {
                    fastnbt::Value::Int(i32_val)
                } else {
                    fastnbt::Value::Long(i)
                }
            } else if let Some(f) = n.as_f64() {
                fastnbt::Value::Double(f)
            } else {
                fastnbt::Value::String(n.to_string())
            }
        }
        Value::String(s) => fastnbt::Value::String(s.clone()),
        Value::Array(arr) => fastnbt::Value::List(arr.iter().map(json_to_nbt).collect()),
        Value::Object(map) => {
            let mut out = HashMap::with_capacity(map.len());
            for (k, val) in map {
                out.insert(k.clone(), json_to_nbt(val));
            }
            fastnbt::Value::Compound(out)
        }
    }
}
