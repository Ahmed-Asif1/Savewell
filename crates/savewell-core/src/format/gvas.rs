//! Pure-Rust Unreal Engine GVAS (`.sav`) codec via `uesave`.
//! Supports Palworld, Deep Rock Galactic, Manor Lords, Lies of P, Sifu, Grounded,
//! and standard UE4/UE5 SaveGame `.sav` files (magic bytes `GVAS` / `47 56 41 53`).

use crate::error::{Result, SavewellError};
use serde_json::Value;
use std::io::Cursor;

pub fn looks_like_gvas(bytes: &[u8]) -> bool {
    bytes.len() >= 16 && &bytes[0..4] == b"GVAS"
}

pub fn decode_gvas_to_json(bytes: &[u8]) -> Result<Value> {
    let save = uesave::Save::read(&mut Cursor::new(bytes))
        .map_err(|e| SavewellError::Parse(format!("Invalid Unreal Engine GVAS save: {e}")))?;
    serde_json::to_value(&save)
        .map_err(|e| SavewellError::Parse(format!("GVAS JSON conversion error: {e}")))
}

pub fn encode_json_to_gvas(value: &Value) -> Result<Vec<u8>> {
    // Strip `serde_json` arbitrary_precision internal wrappers by round-tripping through JSON text
    let json_text =
        serde_json::to_string(value).map_err(|e| SavewellError::Serialize(e.to_string()))?;
    let save: uesave::Save = serde_json::from_str(&json_text)
        .map_err(|e| SavewellError::Serialize(format!("GVAS schema error: {e}")))?;
    let mut out = Vec::new();
    save.write(&mut out)
        .map_err(|e| SavewellError::Serialize(format!("GVAS write error: {e}")))?;
    Ok(out)
}
