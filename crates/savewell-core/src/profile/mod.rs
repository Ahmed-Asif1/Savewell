pub mod ascension;
pub mod dynamic;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileId {
    AscensionSandbox,
    Generic,
}

impl ProfileId {
    pub fn display_name(&self) -> &'static str {
        match self {
            ProfileId::AscensionSandbox => "Ascension Sandbox",
            ProfileId::Generic => "Game Save",
        }
    }

    pub fn process_names(&self) -> &'static [&'static str] {
        match self {
            ProfileId::AscensionSandbox => &["AscensionSandbox"],
            ProfileId::Generic => &[],
        }
    }
}

pub fn detect_profile_from_value(root: &Value) -> ProfileId {
    if ascension::is_ascension_save(root) {
        ProfileId::AscensionSandbox
    } else {
        ProfileId::Generic
    }
}

/// Instant zero-allocation detection directly on raw unpacked UTF-8 JSON bytes!
pub fn detect_profile_from_bytes(raw: &[u8]) -> ProfileId {
    let head = &raw[..raw.len().min(4096)];
    let has_version = find_bytes(head, b"\"Version\":");
    let has_qiera = find_bytes(head, b"\"QiEra\":");
    if has_version && has_qiera {
        return ProfileId::AscensionSandbox;
    }
    if has_version
        && crate::surgical::read_raw_slice(raw, "/PlayerId")
            .ok()
            .flatten()
            .is_some()
        && crate::surgical::read_raw_slice(raw, "/Characters")
            .ok()
            .flatten()
            .is_some()
    {
        return ProfileId::AscensionSandbox;
    }
    ProfileId::Generic
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}
