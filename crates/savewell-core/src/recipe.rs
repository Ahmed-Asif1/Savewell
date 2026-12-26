//! Shareable, data-only TOML recipes (e.g. "Gentle early boost").
//! Recipes expand into standard `PatchOp`s and go through the exact same
//! `preview -> approve -> apply` workflow as manual edits.

use crate::error::{Result, SavewellError};
use crate::patch::PatchOp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    pub name: String,
    pub game: String,
    pub description: String,
    #[serde(default)]
    pub edits: Vec<RecipeEdit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipeEdit {
    pub label: String,
    /// Supports `{player_id}` placeholder for Ascension Sandbox saves.
    pub pointer: String,
    pub value: toml::Value,
}

impl Recipe {
    pub fn parse_toml(src: &str) -> Result<Self> {
        toml::from_str(src).map_err(|e| SavewellError::Parse(format!("Invalid recipe TOML: {e}")))
    }

    pub fn to_patch_ops(&self, player_id: Option<&str>) -> Result<Vec<PatchOp>> {
        let mut ops = Vec::with_capacity(self.edits.len());
        for edit in &self.edits {
            let pointer = match player_id {
                Some(pid) => edit.pointer.replace("{player_id}", pid),
                None => edit.pointer.clone(),
            };
            let json_val = toml_value_to_json(&edit.value)?;
            ops.push(PatchOp::Set {
                pointer,
                value: json_val,
                label: Some(edit.label.clone()),
            });
        }
        Ok(ops)
    }
}

fn toml_value_to_json(v: &toml::Value) -> Result<Value> {
    serde_json::to_value(v).map_err(|e| SavewellError::Serialize(e.to_string()))
}
