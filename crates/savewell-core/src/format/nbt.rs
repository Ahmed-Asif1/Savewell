//! Pure-Rust Named Binary Tag (NBT) codec (`fastnbt`) for Minecraft (`level.dat`,
//! `playerdata/*.dat`) and voxel indie games. Supports GZIP-NBT, Zlib-NBT, and raw NBT.

use crate::error::{Result, SavewellError};
use serde_json::Value;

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
    serde_json::to_value(nbt)
        .map_err(|e| SavewellError::Parse(format!("NBT conversion error: {e}")))
}

pub fn encode_json_to_nbt(value: &Value) -> Result<Vec<u8>> {
    fastnbt::to_bytes(value).map_err(|e| SavewellError::Serialize(format!("NBT encode error: {e}")))
}
