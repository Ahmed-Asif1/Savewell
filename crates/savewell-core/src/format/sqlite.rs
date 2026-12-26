//! SQLite 3 save database codec (`rusqlite` bundled, OS-only so pure core stays WASM-ready).
//! Supports Civilization VI, Hogwarts Legacy, Football Manager, and modern indie SQLite saves
//! (magic bytes `"SQLite format 3\0"`).
//! Exposes tables as clean sections (`/<Table>/<rowid>/<Column>`) and executes strictly
//! validated parameterized `UPDATE` statements on a temporary copy so SQL injection is impossible.

use crate::error::{Result, SavewellError};
use crate::patch::{decode_pointer_tokens, PatchOp};
use rusqlite::{types::ValueRef, Connection, OpenFlags};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";

pub fn looks_like_sqlite(bytes: &[u8]) -> bool {
    bytes.len() >= 16 && &bytes[0..16] == SQLITE_MAGIC
}

/// Decodes a SQLite database into a bounded JSON view (`<table> -> <rowid> -> <col>`).
/// Caps rows per table (250) and skips huge raw BLOBs so inspection stays fast and clean.
pub fn decode_sqlite_bytes(bytes: &[u8]) -> Result<Value> {
    let tmp = tempfile::NamedTempFile::new()
        .map_err(|e| SavewellError::Parse(format!("Temp file error for SQLite decode: {e}")))?;
    fs::write(tmp.path(), bytes).map_err(|e| SavewellError::Io {
        path: tmp.path().to_path_buf(),
        source: e,
    })?;
    decode_sqlite_file(tmp.path())
}

pub fn decode_sqlite_file(path: &Path) -> Result<Value> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| SavewellError::Parse(format!("Could not open SQLite save: {e}")))?;

    let mut table_stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .map_err(|e| SavewellError::Parse(e.to_string()))?;

    let tables: Vec<String> = table_stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| SavewellError::Parse(e.to_string()))?
        .filter_map(|r| r.ok())
        .take(80)
        .collect();

    let mut root = Map::new();

    for table in tables {
        let escaped_table = escape_ident(&table);
        let cols = table_columns(&conn, &table)?;
        if cols.is_empty() {
            continue;
        }
        let col_list = cols
            .iter()
            .map(|c| escape_ident(c))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!("SELECT rowid, {col_list} FROM {escaped_table} LIMIT 250");
        let Ok(mut stmt) = conn.prepare(&sql) else {
            continue;
        };

        let mut rows_map = Map::new();
        let Ok(mut rows) = stmt.query([]) else {
            continue;
        };
        while let Ok(Some(row)) = rows.next() {
            let Ok(rowid) = row.get::<_, i64>(0) else {
                continue;
            };
            let mut row_obj = Map::new();
            for (idx, col_name) in cols.iter().enumerate() {
                let val = match row.get_ref(idx + 1) {
                    Ok(ValueRef::Null) => Value::Null,
                    Ok(ValueRef::Integer(i)) => Value::Number(i.into()),
                    Ok(ValueRef::Real(f)) => serde_json::Number::from_f64(f)
                        .map(Value::Number)
                        .unwrap_or(Value::Null),
                    Ok(ValueRef::Text(t)) => {
                        let s = String::from_utf8_lossy(t);
                        if s.len() > 2048 {
                            Value::String(format!("[text: {} bytes]", s.len()))
                        } else {
                            Value::String(s.into_owned())
                        }
                    }
                    Ok(ValueRef::Blob(b)) => Value::String(format!("[binary: {} bytes]", b.len())),
                    Err(_) => Value::Null,
                };
                row_obj.insert(col_name.clone(), val);
            }
            rows_map.insert(rowid.to_string(), Value::Object(row_obj));
        }

        root.insert(table, Value::Object(rows_map));
    }

    Ok(Value::Object(root))
}

/// Applies targeted cell updates (`/<Table>/<rowid>/<Column>`) onto a copy of the SQLite bytes
/// using strictly schema-validated table/column names and bound SQL parameters.
pub fn patch_sqlite_bytes(original_bytes: &[u8], ops: &[PatchOp]) -> Result<Vec<u8>> {
    let tmp = tempfile::NamedTempFile::new()
        .map_err(|e| SavewellError::Serialize(format!("Temp file error for SQLite patch: {e}")))?;
    fs::write(tmp.path(), original_bytes).map_err(|e| SavewellError::Io {
        path: tmp.path().to_path_buf(),
        source: e,
    })?;

    {
        let mut conn = Connection::open(tmp.path())
            .map_err(|e| SavewellError::Serialize(format!("SQLite open failed: {e}")))?;

        // Build allowlist of real tables -> columns from schema metadata (prevents SQL injection)
        let mut schema: HashMap<String, Vec<String>> = HashMap::new();
        {
            let mut stmt = conn
                .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")
                .map_err(|e| SavewellError::Serialize(e.to_string()))?;
            let tables: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| SavewellError::Serialize(e.to_string()))?
                .filter_map(|r| r.ok())
                .collect();
            for t in tables {
                let cols = table_columns(&conn, &t)?;
                schema.insert(t, cols);
            }
        }

        let tx = conn
            .transaction()
            .map_err(|e| SavewellError::Serialize(e.to_string()))?;

        for op in ops {
            let PatchOp::Set { pointer, value, .. } = op else {
                return Err(SavewellError::Validation(
                    "Deleting SQLite cells directly is disabled; edit the cell value instead."
                        .into(),
                ));
            };
            let tokens = decode_pointer_tokens(pointer)?;
            if tokens.len() != 3 {
                return Err(SavewellError::InvalidPointer(format!(
                    "SQLite pointer must be /<Table>/<rowid>/<Column>, got '{pointer}'"
                )));
            }
            let (table, rowid_str, col) = (&tokens[0], &tokens[1], &tokens[2]);
            let cols = schema.get(table).ok_or_else(|| {
                SavewellError::PointerNotFound(format!("SQLite table '{table}' not found"))
            })?;
            if !cols.iter().any(|c| c == col) {
                return Err(SavewellError::PointerNotFound(format!(
                    "SQLite column '{col}' not found in table '{table}'"
                )));
            }
            let rowid: i64 = rowid_str.parse().map_err(|_| {
                SavewellError::InvalidPointer(format!("Invalid SQLite rowid '{rowid_str}'"))
            })?;

            let sql = format!(
                "UPDATE {} SET {} = ?1 WHERE rowid = ?2",
                escape_ident(table),
                escape_ident(col)
            );
            let param = json_to_sql_value(value);
            let updated = tx
                .execute(&sql, rusqlite::params![param, rowid])
                .map_err(|e| SavewellError::Serialize(format!("SQLite update failed: {e}")))?;
            if updated == 0 {
                return Err(SavewellError::PointerNotFound(format!(
                    "SQLite row {rowid} not found in '{table}'"
                )));
            }
        }

        tx.commit()
            .map_err(|e| SavewellError::Serialize(e.to_string()))?;
    }

    fs::read(tmp.path()).map_err(|e| SavewellError::Io {
        path: tmp.path().to_path_buf(),
        source: e,
    })
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>> {
    let sql = format!("PRAGMA table_info({})", escape_ident(table));
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| SavewellError::Parse(e.to_string()))?;
    let cols = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| SavewellError::Parse(e.to_string()))?
        .filter_map(|r| r.ok())
        .collect();
    Ok(cols)
}

fn escape_ident(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

fn json_to_sql_value(v: &Value) -> rusqlite::types::Value {
    match v {
        Value::Null => rusqlite::types::Value::Null,
        Value::Bool(b) => rusqlite::types::Value::Integer(if *b { 1 } else { 0 }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                rusqlite::types::Value::Integer(i)
            } else if let Some(f) = n.as_f64() {
                rusqlite::types::Value::Real(f)
            } else {
                rusqlite::types::Value::Text(n.to_string())
            }
        }
        Value::String(s) => rusqlite::types::Value::Text(s.clone()),
        other => rusqlite::types::Value::Text(other.to_string()),
    }
}
