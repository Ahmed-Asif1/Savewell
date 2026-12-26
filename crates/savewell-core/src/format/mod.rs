pub mod clausewitz;
pub mod gvas;
pub mod nbt;
#[cfg(feature = "os")]
pub mod sqlite;
pub mod vdf;
pub mod xml;
pub mod yaml;

use crate::error::{Result, SavewellError};
use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::{GzEncoder, ZlibEncoder};
use flate2::Compression;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::{Cursor, Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// Maximum unpacked save size (256 MB) to guard against decompression bombs (gzip/zip/zstd DoS).
pub const MAX_DECOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

fn read_bounded<R: Read>(reader: R, label: &str) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut limited = reader.take(MAX_DECOMPRESSED_BYTES + 1);
    limited
        .read_to_end(&mut buf)
        .map_err(|e| SavewellError::Parse(format!("{label} read failed: {e}")))?;
    if buf.len() as u64 > MAX_DECOMPRESSED_BYTES {
        return Err(SavewellError::Validation(format!(
            "{label} exceeds safe size limit (256 MB)"
        )));
    }
    Ok(buf)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatKind {
    GzipJson,
    ZlibJson,
    ZstdJson,
    RawJson,
    UnityEs3Json,
    RpgMakerLz,
    LzUriJson,
    UrlEncodedJson,
    Base64Json,
    Base64GzipJson,
    Utf16Json,
    ZipJson,
    Xml,
    GzipXml,
    Yaml,
    Vdf,
    PlistXml,
    PlistBinary,
    Nbt,
    GzipNbt,
    Gvas,
    Sqlite,
    Clausewitz,
    ZipClausewitz,
    Toml,
    Ini,
}

impl FormatKind {
    pub fn display_name(&self) -> &'static str {
        match self {
            FormatKind::GzipJson
            | FormatKind::ZlibJson
            | FormatKind::ZstdJson
            | FormatKind::Base64GzipJson => "Compressed save",
            FormatKind::RawJson
            | FormatKind::UnityEs3Json
            | FormatKind::Base64Json
            | FormatKind::Utf16Json => "Standard save",
            FormatKind::RpgMakerLz | FormatKind::LzUriJson | FormatKind::UrlEncodedJson => {
                "Web / HTML5 save"
            }
            FormatKind::ZipJson => "Archive save",
            FormatKind::Xml | FormatKind::GzipXml => "XML save",
            FormatKind::Yaml => "YAML save",
            FormatKind::Vdf => "Valve KeyValues file",
            FormatKind::PlistXml | FormatKind::PlistBinary => "macOS Property List",
            FormatKind::Nbt | FormatKind::GzipNbt => "Minecraft / Voxel NBT",
            FormatKind::Gvas => "Unreal Engine save",
            FormatKind::Sqlite => "SQLite database save",
            FormatKind::Clausewitz | FormatKind::ZipClausewitz => "Paradox strategy save",
            FormatKind::Toml | FormatKind::Ini => "Settings save",
        }
    }

    pub fn technical_name(&self) -> &'static str {
        match self {
            FormatKind::GzipJson => "GZIP-JSON",
            FormatKind::ZlibJson => "Zlib-JSON",
            FormatKind::ZstdJson => "Zstd-JSON",
            FormatKind::RawJson => "JSON",
            FormatKind::UnityEs3Json => "Unity ES3 JSON",
            FormatKind::RpgMakerLz => "LZ-String Base64 (Twine / RPG Maker)",
            FormatKind::LzUriJson => "LZ-String URI (HTML5 / itch.io)",
            FormatKind::UrlEncodedJson => "URL-Encoded JSON (HTML5 / Web)",
            FormatKind::Base64Json => "Base64-JSON",
            FormatKind::Base64GzipJson => "Base64-GZIP-JSON",
            FormatKind::Utf16Json => "UTF-16 JSON",
            FormatKind::ZipJson => "ZIP-JSON",
            FormatKind::Xml => "XML",
            FormatKind::GzipXml => "GZIP-XML",
            FormatKind::Yaml => "YAML",
            FormatKind::Vdf => "Valve VDF",
            FormatKind::PlistXml => "Apple Plist (XML)",
            FormatKind::PlistBinary => "Apple Plist (Binary)",
            FormatKind::Nbt => "NBT",
            FormatKind::GzipNbt => "GZIP-NBT",
            FormatKind::Gvas => "Unreal GVAS",
            FormatKind::Sqlite => "SQLite 3",
            FormatKind::Clausewitz => "Paradox Clausewitz",
            FormatKind::ZipClausewitz => "ZIP-Clausewitz",
            FormatKind::Toml => "TOML",
            FormatKind::Ini => "INI / CFG / Properties",
        }
    }

    pub fn supports_surgical_json(&self) -> bool {
        matches!(
            self,
            FormatKind::GzipJson
                | FormatKind::ZlibJson
                | FormatKind::ZstdJson
                | FormatKind::RawJson
                | FormatKind::UnityEs3Json
                | FormatKind::RpgMakerLz
                | FormatKind::LzUriJson
                | FormatKind::UrlEncodedJson
                | FormatKind::Base64Json
                | FormatKind::Base64GzipJson
                | FormatKind::Utf16Json
                | FormatKind::ZipJson
        )
    }
}

pub struct ZipContext {
    /// Original archive bytes (including any Paradox header prefix before `PK\x03\x04`).
    pub original_bytes: Vec<u8>,
    pub zip_offset: usize,
    pub entry_name: String,
}

pub struct DecodedSave {
    pub format: FormatKind,
    pub value: Option<Value>,
    pub raw_json: Option<Vec<u8>>,
    pub raw_text: Option<String>,
    pub raw_binary: Option<Vec<u8>>,
    pub zip_ctx: Option<ZipContext>,
    pub pretty: bool,
}

pub fn decode_bytes(bytes: &[u8], path: &Path) -> Result<DecodedSave> {
    if bytes.is_empty() {
        return Err(SavewellError::UnsupportedFormat {
            path: path.to_path_buf(),
            reason: "file is empty".into(),
        });
    }

    // 1. GZIP magic: 1F 8B (JSON, XML, or Minecraft/Voxel NBT)
    if bytes.len() >= 2 && bytes[0] == 0x1F && bytes[1] == 0x8B {
        let raw = gunzip(bytes)?;
        if validate_json_envelope(&raw).is_ok() {
            let pretty = raw.iter().take(512).any(|&b| b == b'\n');
            return Ok(DecodedSave {
                format: FormatKind::GzipJson,
                value: None,
                raw_json: Some(raw),
                raw_text: None,
                raw_binary: None,
                zip_ctx: None,
                pretty,
            });
        }
        if nbt::looks_like_nbt_compound(&raw) {
            if let Ok(val) = nbt::decode_nbt_to_json(&raw) {
                return Ok(DecodedSave {
                    format: FormatKind::GzipNbt,
                    value: Some(val),
                    raw_json: None,
                    raw_text: None,
                    raw_binary: None,
                    zip_ctx: None,
                    pretty: true,
                });
            }
        }
        if let Ok(text) = std::str::from_utf8(raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw))
        {
            if xml::looks_like_xml(text.trim()) {
                let val = xml::parse_xml_to_json(text)?;
                return Ok(DecodedSave {
                    format: FormatKind::GzipXml,
                    value: Some(val),
                    raw_json: None,
                    raw_text: Some(text.to_string()),
                    raw_binary: None,
                    zip_ctx: None,
                    pretty: true,
                });
            }
        }
        return Err(SavewellError::Parse(
            "Compressed save is not valid JSON, XML, or NBT".into(),
        ));
    }

    // 1b. Binary Apple Property List (`bplist00`)
    if bytes.len() >= 8 && &bytes[0..8] == b"bplist00" {
        if let Ok(pl) = plist::Value::from_reader(Cursor::new(bytes)) {
            return Ok(DecodedSave {
                format: FormatKind::PlistBinary,
                value: Some(plist_to_json(pl)),
                raw_json: None,
                raw_text: None,
                raw_binary: None,
                zip_ctx: None,
                pretty: true,
            });
        }
    }

    // 1c. Raw NBT (`TAG_Compound` 0x0A)
    if nbt::looks_like_nbt_compound(bytes) {
        if let Ok(val) = nbt::decode_nbt_to_json(bytes) {
            return Ok(DecodedSave {
                format: FormatKind::Nbt,
                value: Some(val),
                raw_json: None,
                raw_text: None,
                raw_binary: None,
                zip_ctx: None,
                pretty: true,
            });
        }
    }

    // 1d. Unreal Engine GVAS (`.sav`, magic `GVAS`)
    if gvas::looks_like_gvas(bytes) {
        let val = gvas::decode_gvas_to_json(bytes)?;
        return Ok(DecodedSave {
            format: FormatKind::Gvas,
            value: Some(val),
            raw_json: None,
            raw_text: None,
            raw_binary: None,
            zip_ctx: None,
            pretty: true,
        });
    }

    // 1e. SQLite 3 database saves (`.db`, `.sqlite`, `.sav`, magic `SQLite format 3\0`)
    #[cfg(feature = "os")]
    if sqlite::looks_like_sqlite(bytes) {
        let val = sqlite::decode_sqlite_bytes(bytes)?;
        return Ok(DecodedSave {
            format: FormatKind::Sqlite,
            value: Some(val),
            raw_json: None,
            raw_text: None,
            raw_binary: Some(bytes.to_vec()),
            zip_ctx: None,
            pretty: true,
        });
    }

    // 2. Zstd magic: 28 B5 2F FD
    if bytes.len() >= 4
        && bytes[0] == 0x28
        && bytes[1] == 0xB5
        && bytes[2] == 0x2F
        && bytes[3] == 0xFD
    {
        let decoder = zstd::stream::Decoder::new(bytes)
            .map_err(|e| SavewellError::Parse(format!("Zstd decompression failed: {e}")))?;
        let raw = read_bounded(decoder, "Zstd save payload")?;
        validate_json_envelope(&raw)?;
        let pretty = raw.iter().take(512).any(|&b| b == b'\n');
        return Ok(DecodedSave {
            format: FormatKind::ZstdJson,
            value: None,
            raw_json: Some(raw),
            raw_text: None,
            raw_binary: None,
            zip_ctx: None,
            pretty,
        });
    }

    // 3. ZIP archive (Disco Elysium, Stellaris, EU4, Ren'Py) OR CK3 header + embedded ZIP
    if let Some(zip_offset) = find_zip_offset(bytes) {
        if let Some(decoded) = try_decode_zip(bytes, zip_offset)? {
            return Ok(decoded);
        }
    }

    // 4. Zlib magic
    if bytes.len() >= 2 && bytes[0] == 0x78 && matches!(bytes[1], 0x01 | 0x5E | 0x9C | 0xDA) {
        let decoder = ZlibDecoder::new(bytes);
        if let Ok(raw) = read_bounded(decoder, "Zlib save payload") {
            if validate_json_envelope(&raw).is_ok() {
                let pretty = raw.iter().take(512).any(|&b| b == b'\n');
                return Ok(DecodedSave {
                    format: FormatKind::ZlibJson,
                    value: None,
                    raw_json: Some(raw),
                    raw_text: None,
                    raw_binary: None,
                    zip_ctx: None,
                    pretty,
                });
            }
        }
    }

    // 5. UTF-16LE BOM (FF FE) JSON
    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        if let Ok(text) = String::from_utf16(&u16s) {
            let raw = text.into_bytes();
            if validate_json_envelope(&raw).is_ok() {
                let pretty = raw.iter().take(512).any(|&b| b == b'\n');
                return Ok(DecodedSave {
                    format: FormatKind::Utf16Json,
                    value: None,
                    raw_json: Some(raw),
                    raw_text: None,
                    raw_binary: None,
                    zip_ctx: None,
                    pretty,
                });
            }
        }
    }

    // 6. UTF-8 / Latin-1 text formats
    let stripped = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Paradox Victoria II / EU4 saves may contain Windows-1252 characters; handle cleanly
    if matches!(ext.as_str(), "v2" | "eu4" | "ck3")
        || clausewitz::looks_like_clausewitz(&String::from_utf8_lossy(
            &stripped[..stripped.len().min(1024)],
        ))
    {
        let text = String::from_utf8_lossy(stripped).into_owned();
        if clausewitz::looks_like_clausewitz(&text) {
            let summary = clausewitz::parse_clausewitz_summary(&text, 4000);
            return Ok(DecodedSave {
                format: FormatKind::Clausewitz,
                value: Some(summary),
                raw_json: None,
                raw_text: Some(text),
                raw_binary: None,
                zip_ctx: None,
                pretty: true,
            });
        }
    }

    let text = std::str::from_utf8(stripped).map_err(|_| SavewellError::UnsupportedFormat {
        path: path.to_path_buf(),
        reason: "binary format is not supported yet".into(),
    })?;
    let trimmed = text.trim();

    // 6a-pre. Apple XML Property List (`.plist` / macOS Unity PlayerPrefs)
    if trimmed.contains("<!DOCTYPE plist") || (ext == "plist" && trimmed.starts_with('<')) {
        if let Ok(pl) = plist::Value::from_reader(Cursor::new(stripped)) {
            return Ok(DecodedSave {
                format: FormatKind::PlistXml,
                value: Some(plist_to_json(pl)),
                raw_json: None,
                raw_text: None,
                raw_binary: None,
                zip_ctx: None,
                pretty: true,
            });
        }
    }

    // 6a-xml. XML saves (Stardew Valley, RimWorld, Unity Linux PlayerPrefs, FTL, Space Engineers)
    if xml::looks_like_xml(trimmed) {
        let parsed = xml::parse_xml_to_json(text)?;
        return Ok(DecodedSave {
            format: FormatKind::Xml,
            value: Some(parsed),
            raw_json: None,
            raw_text: Some(text.to_string()),
            raw_binary: None,
            zip_ctx: None,
            pretty: true,
        });
    }

    // 6a. Strict JSON (or Unity Easy Save 3 JSON with bare NaN/Infinity literals)
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if validate_strict_json_if_small_or_fast(stripped, ext == "json") {
            let pretty = stripped.iter().take(512).any(|&b| b == b'\n');
            return Ok(DecodedSave {
                format: FormatKind::RawJson,
                value: None,
                raw_json: Some(stripped.to_vec()),
                raw_text: None,
                raw_binary: None,
                zip_ctx: None,
                pretty,
            });
        } else if looks_like_unity_es3_json(trimmed) {
            let sanitized = sanitize_es3_nan_infinity(trimmed);
            if let Ok(parsed) = serde_json::from_str::<Value>(&sanitized) {
                let pretty = stripped.iter().take(512).any(|&b| b == b'\n');
                return Ok(DecodedSave {
                    format: FormatKind::UnityEs3Json,
                    value: Some(parsed),
                    raw_json: Some(stripped.to_vec()),
                    raw_text: None,
                    raw_binary: None,
                    zip_ctx: None,
                    pretty,
                });
            }
        } else if ext == "json" {
            let _: Value = serde_json::from_slice(stripped)
                .map_err(|e| SavewellError::Parse(format!("Invalid strict JSON: {e}")))?;
        }
    }

    // 6b-url. URL-encoded JSON (HTML5 / itch.io / idle & browser games: `%7B%22...%22%7D`)
    if trimmed.starts_with("%7B")
        || trimmed.starts_with("%7b")
        || trimmed.starts_with("%5B")
        || trimmed.starts_with("%5b")
    {
        if let Some(decoded) = percent_decode(trimmed) {
            if validate_json_envelope(&decoded).is_ok() {
                let pretty = decoded.iter().take(512).any(|&b| b == b'\n');
                return Ok(DecodedSave {
                    format: FormatKind::UrlEncodedJson,
                    value: None,
                    raw_json: Some(decoded),
                    raw_text: None,
                    raw_binary: None,
                    zip_ctx: None,
                    pretty,
                });
            }
        }
    }

    // 6b-rpg. RPG Maker MV/MZ & Twine/SugarCube HTML5 (LZ-String Base64 or URI-Component JSON)
    let compact_b64: String = trimmed
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    if matches!(
        ext.as_str(),
        "rpgsave" | "rmmzsave" | "save" | "twine" | "sugarcube" | "b64" | "ls" | "txt"
    ) || looks_like_base64(&compact_b64)
        || compact_b64.contains('-')
        || compact_b64.contains('$')
    {
        let prefer_uri = compact_b64.contains('-') || compact_b64.contains('$');
        if prefer_uri {
            if let Some(u16s) = lz_str::decompress_from_encoded_uri_component(&compact_b64) {
                if let Ok(unpacked) = String::from_utf16(&u16s) {
                    let raw = unpacked.into_bytes();
                    if validate_json_envelope(&raw).is_ok() {
                        let pretty = raw.iter().take(512).any(|&b| b == b'\n');
                        return Ok(DecodedSave {
                            format: FormatKind::LzUriJson,
                            value: None,
                            raw_json: Some(raw),
                            raw_text: None,
                            raw_binary: None,
                            zip_ctx: None,
                            pretty,
                        });
                    }
                }
            }
        }
        if let Some(u16s) = lz_str::decompress_from_base64(&compact_b64) {
            if let Ok(unpacked) = String::from_utf16(&u16s) {
                let raw = unpacked.into_bytes();
                if validate_json_envelope(&raw).is_ok() {
                    let pretty = raw.iter().take(512).any(|&b| b == b'\n');
                    return Ok(DecodedSave {
                        format: FormatKind::RpgMakerLz,
                        value: None,
                        raw_json: Some(raw),
                        raw_text: None,
                        raw_binary: None,
                        zip_ctx: None,
                        pretty,
                    });
                }
            }
        }
        if !prefer_uri {
            if let Some(u16s) = lz_str::decompress_from_encoded_uri_component(&compact_b64) {
                if let Ok(unpacked) = String::from_utf16(&u16s) {
                    let raw = unpacked.into_bytes();
                    if validate_json_envelope(&raw).is_ok() {
                        let pretty = raw.iter().take(512).any(|&b| b == b'\n');
                        return Ok(DecodedSave {
                            format: FormatKind::LzUriJson,
                            value: None,
                            raw_json: Some(raw),
                            raw_text: None,
                            raw_binary: None,
                            zip_ctx: None,
                            pretty,
                        });
                    }
                }
            }
        }
    }

    // 6b. Base64-wrapped JSON or GZIP-JSON
    if looks_like_base64(&compact_b64) {
        if let Some(decoded) = base64_decode(&compact_b64) {
            if decoded.len() >= 2 && decoded[0] == 0x1F && decoded[1] == 0x8B {
                if let Ok(raw) = gunzip(&decoded) {
                    if validate_json_envelope(&raw).is_ok() {
                        let pretty = raw.iter().take(512).any(|&b| b == b'\n');
                        return Ok(DecodedSave {
                            format: FormatKind::Base64GzipJson,
                            value: None,
                            raw_json: Some(raw),
                            raw_text: None,
                            raw_binary: None,
                            zip_ctx: None,
                            pretty,
                        });
                    }
                }
            } else if validate_json_envelope(&decoded).is_ok() {
                let pretty = decoded.iter().take(512).any(|&b| b == b'\n');
                return Ok(DecodedSave {
                    format: FormatKind::Base64Json,
                    value: None,
                    raw_json: Some(decoded),
                    raw_text: None,
                    raw_binary: None,
                    zip_ctx: None,
                    pretty,
                });
            }
        }
    }

    // 6c-vdf. Valve KeyValues / VDF (`.vdf`, `.acf`)
    if matches!(ext.as_str(), "vdf" | "acf") || vdf::looks_like_vdf(text) {
        if let Ok(parsed) = vdf::parse_vdf_to_json(text) {
            return Ok(DecodedSave {
                format: FormatKind::Vdf,
                value: Some(parsed),
                raw_json: None,
                raw_text: Some(text.to_string()),
                raw_binary: None,
                zip_ctx: None,
                pretty: true,
            });
        }
    }

    // 6c-yaml. YAML saves & mod configs (`.yaml`, `.yml`)
    if matches!(ext.as_str(), "yaml" | "yml") {
        let parsed = yaml::parse_yaml_to_json(text)?;
        return Ok(DecodedSave {
            format: FormatKind::Yaml,
            value: Some(parsed),
            raw_json: None,
            raw_text: Some(text.to_string()),
            raw_binary: None,
            zip_ctx: None,
            pretty: true,
        });
    }

    // 6c. TOML
    if ext == "toml" {
        let doc = text
            .parse::<toml_edit::DocumentMut>()
            .map_err(|e| SavewellError::Parse(format!("TOML parse error: {e}")))?;
        return Ok(DecodedSave {
            format: FormatKind::Toml,
            value: Some(toml_item_to_json(doc.as_item())),
            raw_json: None,
            raw_text: None,
            raw_binary: None,
            zip_ctx: None,
            pretty: true,
        });
    }

    // 6d. INI / CFG / Java .properties (including Godot ConfigFile, Unreal INI, Minecraft options.txt)
    if matches!(ext.as_str(), "ini" | "cfg" | "conf" | "properties") || looks_like_ini(text) {
        return Ok(DecodedSave {
            format: FormatKind::Ini,
            value: Some(parse_ini_to_json(text)),
            raw_json: None,
            raw_text: Some(text.to_string()),
            raw_binary: None,
            zip_ctx: None,
            pretty: true,
        });
    }

    if let Ok(doc) = text.parse::<toml_edit::DocumentMut>() {
        return Ok(DecodedSave {
            format: FormatKind::Toml,
            value: Some(toml_item_to_json(doc.as_item())),
            raw_json: None,
            raw_text: None,
            raw_binary: None,
            zip_ctx: None,
            pretty: true,
        });
    }

    Err(SavewellError::UnsupportedFormat {
        path: path.to_path_buf(),
        reason: "unrecognized file format".into(),
    })
}

fn find_zip_offset(bytes: &[u8]) -> Option<usize> {
    if bytes.len() >= 4 && &bytes[0..4] == b"PK\x03\x04" {
        return Some(0);
    }
    // Paradox CK3 compressed saves have a text header (`SAV01...` + `meta_data={...}`) followed by PK\x03\x04
    if bytes.starts_with(b"SAV01") {
        let search_limit = bytes.len().min(256 * 1024);
        return bytes[..search_limit]
            .windows(4)
            .position(|w| w == b"PK\x03\x04");
    }
    None
}

fn try_decode_zip(bytes: &[u8], zip_offset: usize) -> Result<Option<DecodedSave>> {
    let cursor = Cursor::new(&bytes[zip_offset..]);
    let Ok(mut archive) = ZipArchive::new(cursor) else {
        return Ok(None);
    };

    // Prefer the largest editable JSON entry inside the ZIP (e.g. Disco Elysium's `.2nd.ntwtf.json` or Ren'Py's `json`)
    let mut best_json: Option<(String, u64)> = None;
    let mut clausewitz_entry: Option<String> = None;

    for i in 0..archive.len() {
        let Ok(file) = archive.by_index(i) else {
            continue;
        };
        if file.is_dir() {
            continue;
        }
        let name = file.name().to_string();
        let lower = name.to_ascii_lowercase();
        let size = file.size();

        if lower.ends_with(".json") || lower == "json" {
            if best_json.as_ref().is_none_or(|(_, s)| size > *s) {
                best_json = Some((name, size));
            }
        } else if lower == "gamestate" || lower == "meta" {
            // Prefer `meta` for fast clean editing or `gamestate` if meta absent
            if clausewitz_entry.is_none() || lower == "gamestate" {
                clausewitz_entry = Some(name);
            }
        }
    }

    if let Some((entry_name, _)) = best_json {
        let entry = archive
            .by_name(&entry_name)
            .map_err(|e| SavewellError::Parse(e.to_string()))?;
        let raw = read_bounded(entry, "ZIP save entry")?;
        if validate_json_envelope(&raw).is_ok() {
            let pretty = raw.iter().take(512).any(|&b| b == b'\n');
            return Ok(Some(DecodedSave {
                format: FormatKind::ZipJson,
                value: None,
                raw_json: Some(raw),
                raw_text: None,
                raw_binary: None,
                zip_ctx: Some(ZipContext {
                    original_bytes: bytes.to_vec(),
                    zip_offset,
                    entry_name,
                }),
                pretty,
            }));
        }
    }

    if let Some(entry_name) = clausewitz_entry {
        let entry = archive
            .by_name(&entry_name)
            .map_err(|e| SavewellError::Parse(e.to_string()))?;
        let raw = read_bounded(entry, "ZIP save entry")?;
        let text = String::from_utf8_lossy(&raw).into_owned();
        let summary = clausewitz::parse_clausewitz_summary(&text, 4000);
        return Ok(Some(DecodedSave {
            format: FormatKind::ZipClausewitz,
            value: Some(summary),
            raw_json: None,
            raw_text: Some(text),
            raw_binary: None,
            zip_ctx: Some(ZipContext {
                original_bytes: bytes.to_vec(),
                zip_offset,
                entry_name,
            }),
            pretty: true,
        }));
    }

    Ok(None)
}

/// Replaces only `ctx.entry_name` inside the ZIP archive, preserving any prefix header and all other entries!
pub fn replace_zip_entry(ctx: &ZipContext, new_payload: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(ctx.original_bytes.len());
    out.extend_from_slice(&ctx.original_bytes[..ctx.zip_offset]);

    let mut zip_buf = Cursor::new(Vec::new());
    {
        let mut src = ZipArchive::new(Cursor::new(&ctx.original_bytes[ctx.zip_offset..]))
            .map_err(|e| SavewellError::Serialize(e.to_string()))?;
        let mut dst = ZipWriter::new(&mut zip_buf);

        for i in 0..src.len() {
            let mut file = src
                .by_index(i)
                .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            let name = file.name().to_string();
            let options = SimpleFileOptions::default().compression_method(file.compression());
            if name == ctx.entry_name {
                dst.start_file(&name, options)
                    .map_err(|e| SavewellError::Serialize(e.to_string()))?;
                dst.write_all(new_payload)
                    .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            } else if file.is_dir() {
                dst.add_directory(&name, options)
                    .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            } else {
                let mut existing = Vec::new();
                file.read_to_end(&mut existing)
                    .map_err(|e| SavewellError::Serialize(e.to_string()))?;
                dst.start_file(&name, options)
                    .map_err(|e| SavewellError::Serialize(e.to_string()))?;
                dst.write_all(&existing)
                    .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            }
        }
        dst.finish()
            .map_err(|e| SavewellError::Serialize(e.to_string()))?;
    }

    out.extend_from_slice(&zip_buf.into_inner());
    Ok(out)
}

fn gunzip(bytes: &[u8]) -> Result<Vec<u8>> {
    let decoder = GzDecoder::new(bytes);
    read_bounded(decoder, "Compressed data")
}

fn validate_json_envelope(raw: &[u8]) -> Result<()> {
    let s = std::str::from_utf8(raw)
        .map_err(|e| SavewellError::Parse(format!("Payload is not UTF-8 text: {e}")))?;
    let t = s.trim();
    let valid_outer =
        (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']'));
    if !valid_outer {
        return Err(SavewellError::Parse(
            "Payload is not valid strict JSON".into(),
        ));
    }
    if raw.len() <= 4 * 1024 * 1024 {
        let _: serde::de::IgnoredAny = serde_json::from_slice(raw)
            .map_err(|e| SavewellError::Parse(format!("Payload is not valid strict JSON: {e}")))?;
    }
    Ok(())
}

fn validate_strict_json_if_small_or_fast(raw: &[u8], force_json: bool) -> bool {
    let Ok(s) = std::str::from_utf8(raw) else {
        return false;
    };
    let t = s.trim();
    let valid_outer =
        (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']'));
    if !valid_outer {
        return false;
    }
    if raw.len() <= 4 * 1024 * 1024 || force_json {
        serde_json::from_slice::<serde::de::IgnoredAny>(raw).is_ok()
    } else {
        true
    }
}

fn looks_like_unity_es3_json(trimmed: &str) -> bool {
    trimmed.starts_with('{')
        && trimmed.ends_with('}')
        && (trimmed.contains("\"__type\":")
            || trimmed.contains(",NaN,")
            || trimmed.contains(":NaN"))
}

/// Replaces bare Unity ES3 `NaN` / `Infinity` / `-Infinity` tokens outside JSON strings with `null`
/// for read-only inspection while keeping `raw_json` untouched for surgical byte-span patching.
pub fn sanitize_es3_nan_infinity(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut in_str = false;
    let mut esc = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            out.push(b as char);
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b"NaN") && is_token_boundary(bytes, i + 3) {
            out.push_str("null");
            i += 3;
            continue;
        }
        if bytes[i..].starts_with(b"-Infinity") && is_token_boundary(bytes, i + 9) {
            out.push_str("null");
            i += 9;
            continue;
        }
        if bytes[i..].starts_with(b"Infinity") && is_token_boundary(bytes, i + 8) {
            out.push_str("null");
            i += 8;
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_token_boundary(bytes: &[u8], pos: usize) -> bool {
    pos >= bytes.len()
        || matches!(
            bytes[pos],
            b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n'
        )
}

pub fn wrap_raw_json(json_bytes: &[u8], format: FormatKind) -> Result<Vec<u8>> {
    match format {
        FormatKind::GzipJson => {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
            encoder
                .write_all(json_bytes)
                .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            encoder
                .finish()
                .map_err(|e| SavewellError::Serialize(e.to_string()))
        }
        FormatKind::ZlibJson => {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder
                .write_all(json_bytes)
                .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            encoder
                .finish()
                .map_err(|e| SavewellError::Serialize(e.to_string()))
        }
        FormatKind::ZstdJson => zstd::stream::encode_all(json_bytes, 3)
            .map_err(|e| SavewellError::Serialize(e.to_string())),
        FormatKind::RawJson | FormatKind::UnityEs3Json => Ok(json_bytes.to_vec()),
        FormatKind::RpgMakerLz => {
            let s = std::str::from_utf8(json_bytes)
                .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            Ok(lz_str::compress_to_base64(s).into_bytes())
        }
        FormatKind::LzUriJson => {
            let s = std::str::from_utf8(json_bytes)
                .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            Ok(lz_str::compress_to_encoded_uri_component(s).into_bytes())
        }
        FormatKind::UrlEncodedJson => Ok(percent_encode(json_bytes).into_bytes()),
        FormatKind::Base64Json => Ok(base64_encode(json_bytes).into_bytes()),
        FormatKind::Base64GzipJson => {
            let gz = wrap_raw_json(json_bytes, FormatKind::GzipJson)?;
            Ok(base64_encode(&gz).into_bytes())
        }
        FormatKind::Utf16Json => {
            let s = std::str::from_utf8(json_bytes)
                .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            let mut out = Vec::with_capacity(2 + s.len() * 2);
            out.extend_from_slice(&[0xFF, 0xFE]);
            for u in s.encode_utf16() {
                out.extend_from_slice(&u.to_le_bytes());
            }
            Ok(out)
        }
        _ => Err(SavewellError::Serialize(
            "Format requires container-aware encoding".into(),
        )),
    }
}

pub fn encode_value(value: &Value, format: FormatKind, pretty: bool) -> Result<Vec<u8>> {
    if format.supports_surgical_json() && format != FormatKind::ZipJson {
        let json_bytes = if pretty {
            serde_json::to_vec_pretty(value)
        } else {
            serde_json::to_vec(value)
        }
        .map_err(|e| SavewellError::Serialize(e.to_string()))?;
        return wrap_raw_json(&json_bytes, format);
    }
    match format {
        FormatKind::Toml => Ok(json_to_toml_doc(value)?.to_string().into_bytes()),
        FormatKind::Ini => Ok(json_to_ini(value)?.into_bytes()),
        FormatKind::Yaml => Ok(yaml::encode_json_to_yaml(value)?.into_bytes()),
        FormatKind::PlistXml => {
            let mut out = Vec::new();
            let pl = json_to_plist(value);
            pl.to_writer_xml(&mut out)
                .map_err(|e| SavewellError::Serialize(format!("Plist XML encode error: {e}")))?;
            Ok(out)
        }
        FormatKind::PlistBinary => {
            let mut out = Vec::new();
            let pl = json_to_plist(value);
            pl.to_writer_binary(&mut out)
                .map_err(|e| SavewellError::Serialize(format!("Plist binary encode error: {e}")))?;
            Ok(out)
        }
        FormatKind::Nbt => nbt::encode_json_to_nbt(value),
        FormatKind::GzipNbt => {
            let raw = nbt::encode_json_to_nbt(value)?;
            wrap_raw_json(&raw, FormatKind::GzipJson)
        }
        FormatKind::Gvas => gvas::encode_json_to_gvas(value),
        _ => Err(SavewellError::Serialize(
            "Use document-aware encoder for container formats".into(),
        )),
    }
}

fn looks_like_base64(s: &str) -> bool {
    let clean_len = s.bytes().filter(|b| !b.is_ascii_whitespace()).count();
    if clean_len < 16 || !clean_len.is_multiple_of(4) {
        return false;
    }
    s.bytes().all(|b| {
        b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'\r' | b'\n' | b' ')
    })
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals = Vec::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64,
            _ => return None,
        };
        vals.push(v);
    }
    if !vals.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity((vals.len() / 4) * 3);
    for &[a, b, c, d] in vals.as_chunks::<4>().0 {
        if a == 64 || b == 64 {
            return None;
        }
        out.push((a << 2) | (b >> 4));
        if c != 64 {
            out.push((b << 4) | (c >> 2));
            if d != 64 {
                out.push((c << 6) | d);
            }
        }
    }
    Some(out)
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn looks_like_ini(text: &str) -> bool {
    let mut kv_lines = 0usize;
    for line in text.lines().take(40) {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(';') {
            continue;
        }
        if (l.starts_with('[') && l.ends_with(']')) || l.contains('=') {
            kv_lines += 1;
        }
    }
    kv_lines >= 2
}

fn parse_ini_to_json(text: &str) -> Value {
    let mut root = Map::new();
    let mut current_section = String::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with(';') || l.starts_with('#') {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') && l.len() >= 2 {
            current_section = l[1..l.len() - 1].trim().to_string();
            root.entry(current_section.clone())
                .or_insert_with(|| Value::Object(Map::new()));
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            let key = k.trim().to_string();
            let val = parse_scalar_str(v.trim());
            if current_section.is_empty() {
                root.insert(key, val);
            } else if let Some(Value::Object(sec)) = root.get_mut(&current_section) {
                sec.insert(key, val);
            }
        }
    }
    Value::Object(root)
}

fn parse_scalar_str(raw: &str) -> Value {
    if raw.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if raw.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    if let Ok(num) = raw.parse::<serde_json::Number>() {
        return Value::Number(num);
    }
    let unquoted = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(raw);
    Value::String(unquoted.to_string())
}

fn json_to_ini(value: &Value) -> Result<String> {
    let obj = value
        .as_object()
        .ok_or_else(|| SavewellError::Serialize("INI root must be an object".into()))?;
    let mut out = String::new();
    for (k, v) in obj {
        if !v.is_object() {
            out.push_str(&format!("{k}={}\n", ini_value_str(v)));
        }
    }
    for (k, v) in obj {
        if let Some(sec) = v.as_object() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!("[{k}]\n"));
            for (sk, sv) in sec {
                out.push_str(&format!("{sk}={}\n", ini_value_str(sv)));
            }
        }
    }
    Ok(out)
}

/// Comment- and order-preserving surgical line patcher for INI / CFG / Java `.properties`.
pub fn patch_ini_text(original: &str, ops: &[crate::patch::PatchOp]) -> Result<String> {
    let mut targets: Vec<(String, String, Value)> = Vec::new();
    for op in ops {
        let crate::patch::PatchOp::Set { pointer, value, .. } = op else {
            continue;
        };
        let tokens = crate::patch::decode_pointer_tokens(pointer)?;
        match tokens.as_slice() {
            [k] => targets.push((String::new(), k.clone(), value.clone())),
            [sec, k] => targets.push((sec.clone(), k.clone(), value.clone())),
            _ => {
                return Err(SavewellError::Validation(format!(
                    "INI supports top-level or [Section]/key fields only: {pointer}"
                )));
            }
        }
    }

    let mut out = String::with_capacity(original.len() + 64);
    let mut current_section = String::new();
    let mut matched = vec![false; targets.len()];

    for segment in original.split_inclusive('\n') {
        let trimmed = segment.trim();
        let ending = if segment.ends_with("\r\n") {
            "\r\n"
        } else if segment.ends_with('\n') {
            "\n"
        } else {
            ""
        };

        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
            current_section = trimmed[1..trimmed.len() - 1].trim().to_string();
            out.push_str(segment);
            continue;
        }

        if !trimmed.is_empty() && !trimmed.starts_with(';') && !trimmed.starts_with('#') {
            if let Some((raw_k, raw_v)) = trimmed.split_once('=') {
                let key = raw_k.trim();
                if let Some((idx, (_, _, new_val))) = targets
                    .iter()
                    .enumerate()
                    .find(|(_, (sec, k, _))| sec == &current_section && k == key)
                {
                    let was_quoted = raw_v.trim().starts_with('"') && raw_v.trim().ends_with('"');
                    let formatted = if was_quoted && new_val.is_string() {
                        format!("\"{}\"", ini_value_str(new_val))
                    } else {
                        ini_value_str(new_val)
                    };
                    let sep = if raw_k.ends_with(' ') || raw_v.starts_with(' ') {
                        " = "
                    } else {
                        "="
                    };
                    out.push_str(&format!("{key}{sep}{formatted}{ending}"));
                    matched[idx] = true;
                    continue;
                }
            }
        }

        out.push_str(segment);
    }

    // Append any newly added keys cleanly if not found in existing file
    for (idx, (sec, k, val)) in targets.iter().enumerate() {
        if !matched[idx] {
            if !out.ends_with('\n') && !out.is_empty() {
                out.push('\n');
            }
            if !sec.is_empty() && sec != &current_section {
                out.push_str(&format!("\n[{sec}]\n"));
                current_section = sec.clone();
            }
            out.push_str(&format!("{k}={}\n", ini_value_str(val)));
        }
    }

    Ok(out)
}

fn plist_to_json(v: plist::Value) -> Value {
    match v {
        plist::Value::Array(arr) => Value::Array(arr.into_iter().map(plist_to_json).collect()),
        plist::Value::Dictionary(dict) => {
            let mut out = Map::new();
            for (k, val) in dict {
                out.insert(k, plist_to_json(val));
            }
            Value::Object(out)
        }
        plist::Value::Boolean(b) => Value::Bool(b),
        plist::Value::Data(bytes) => Value::String(base64_encode(&bytes)),
        plist::Value::Date(d) => Value::String(d.to_xml_format()),
        plist::Value::Real(f) => serde_json::Number::from_f64(f)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        plist::Value::Integer(i) => {
            if let Some(s) = i.as_signed() {
                Value::Number(s.into())
            } else if let Some(u) = i.as_unsigned() {
                Value::Number(u.into())
            } else {
                Value::Null
            }
        }
        plist::Value::String(s) => Value::String(s),
        plist::Value::Uid(u) => Value::Number(u.get().into()),
        _ => Value::Null,
    }
}

fn json_to_plist(v: &Value) -> plist::Value {
    match v {
        Value::Null => plist::Value::String(String::new()),
        Value::Bool(b) => plist::Value::Boolean(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                plist::Value::Integer(i.into())
            } else if let Some(u) = n.as_u64() {
                plist::Value::Integer(u.into())
            } else if let Some(f) = n.as_f64() {
                plist::Value::Real(f)
            } else {
                plist::Value::String(n.to_string())
            }
        }
        Value::String(s) => plist::Value::String(s.clone()),
        Value::Array(arr) => plist::Value::Array(arr.iter().map(json_to_plist).collect()),
        Value::Object(map) => {
            let mut dict = plist::Dictionary::new();
            for (k, val) in map {
                dict.insert(k.clone(), json_to_plist(val));
            }
            plist::Value::Dictionary(dict)
        }
    }
}

fn ini_value_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn toml_item_to_json(item: &toml_edit::Item) -> Value {
    match item {
        toml_edit::Item::Table(t) => {
            let mut m = Map::new();
            for (k, v) in t.iter() {
                m.insert(k.to_string(), toml_item_to_json(v));
            }
            Value::Object(m)
        }
        toml_edit::Item::Value(v) => toml_val_to_json(v),
        toml_edit::Item::ArrayOfTables(arr) => {
            let list = arr
                .iter()
                .map(|t| {
                    let mut m = Map::new();
                    for (k, v) in t.iter() {
                        m.insert(k.to_string(), toml_item_to_json(v));
                    }
                    Value::Object(m)
                })
                .collect();
            Value::Array(list)
        }
        toml_edit::Item::None => Value::Null,
    }
}

fn toml_val_to_json(val: &toml_edit::Value) -> Value {
    match val {
        toml_edit::Value::String(s) => Value::String(s.value().clone()),
        toml_edit::Value::Integer(i) => serde_json::Number::from(*i.value()).into(),
        toml_edit::Value::Float(f) => serde_json::Number::from_f64(*f.value())
            .map(Value::Number)
            .unwrap_or(Value::Null),
        toml_edit::Value::Boolean(b) => Value::Bool(*b.value()),
        toml_edit::Value::Datetime(d) => Value::String(d.value().to_string()),
        toml_edit::Value::Array(arr) => Value::Array(arr.iter().map(toml_val_to_json).collect()),
        toml_edit::Value::InlineTable(t) => {
            let mut m = Map::new();
            for (k, v) in t.iter() {
                m.insert(k.to_string(), toml_val_to_json(v));
            }
            Value::Object(m)
        }
    }
}

fn json_to_toml_doc(value: &Value) -> Result<toml_edit::DocumentMut> {
    let obj = value
        .as_object()
        .ok_or_else(|| SavewellError::Serialize("TOML root must be an object".into()))?;
    let mut doc = toml_edit::DocumentMut::new();
    for (k, v) in obj {
        doc.insert(k, json_to_toml_item(v)?);
    }
    Ok(doc)
}

fn json_to_toml_item(value: &Value) -> Result<toml_edit::Item> {
    match value {
        Value::Object(map) => {
            let mut table = toml_edit::Table::new();
            for (k, v) in map {
                table.insert(k, json_to_toml_item(v)?);
            }
            Ok(toml_edit::Item::Table(table))
        }
        _ => Ok(toml_edit::Item::Value(json_to_toml_val(value)?)),
    }
}

fn json_to_toml_val(value: &Value) -> Result<toml_edit::Value> {
    match value {
        Value::String(s) => Ok(toml_edit::Value::from(s.as_str())),
        Value::Bool(b) => Ok(toml_edit::Value::from(*b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(toml_edit::Value::from(i))
            } else if let Some(f) = n.as_f64() {
                Ok(toml_edit::Value::from(f))
            } else {
                Ok(toml_edit::Value::from(n.to_string()))
            }
        }
        Value::Array(arr) => {
            let mut out = toml_edit::Array::new();
            for item in arr {
                out.push(json_to_toml_val(item)?);
            }
            Ok(toml_edit::Value::Array(out))
        }
        Value::Object(map) => {
            let mut t = toml_edit::InlineTable::new();
            for (k, v) in map {
                t.insert(k, json_to_toml_val(v)?);
            }
            Ok(toml_edit::Value::InlineTable(t))
        }
        Value::Null => Ok(toml_edit::Value::from("")),
    }
}

fn percent_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(out)
}

fn percent_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}
