use crate::document::SaveDocument;
use crate::error::{Result, SavewellError};
use crate::patch::{DiffEntry, PatchOp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const SUPPORTED_VERSIONS: &[i64] = &[40];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealmInfo {
    pub id: String,
    pub label: String,
    pub stages: u32,
    pub stage_base_qi: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AscensionCatalogs {
    pub elements: Vec<String>,
    pub realms: Vec<RealmInfo>,
    pub traits: Vec<String>,
    pub daos: Vec<String>,
    pub professions: Vec<String>,
    pub difficulties: Vec<String>,
    pub fates: Vec<String>,
    pub physiques: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttributesView {
    pub strength: i64,
    pub agility: i64,
    pub constitution: i64,
    pub spirit: i64,
    pub comprehension: i64,
    pub luck: i64,
    pub charm: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CultivationView {
    pub realm: String,
    pub stage: i64,
    pub qi: f64,
    pub foundation: f64,
    pub immortal_qi: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RootAffinityView {
    pub element: String,
    pub purity: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaoEntryView {
    pub name: String,
    pub level: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfessionEntryView {
    pub name: String,
    pub level: f64,
    pub union_tier: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryItemView {
    pub index: usize,
    pub id: String,
    pub name: String,
    pub kind: String,
    pub grade: i64,
    pub quality: f64,
    pub count: i64,
    pub element: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AscensionView {
    pub world_name: String,
    pub version: i64,
    pub version_supported: bool,
    pub qi_era: String,
    pub year: i64,
    pub player_id: String,
    pub player_pointer: String,
    pub display_name: String,
    pub species: Option<String>,
    pub difficulty: String,
    pub alive: bool,
    pub physique_id: String,
    pub fate: String,
    pub attributes: AttributesView,
    pub cultivation: CultivationView,
    pub spirit_stones: i64,
    pub dao_heart: f64,
    pub karma: f64,
    pub fame: i64,
    pub infamy: i64,
    pub bloodline_purity: f64,
    pub bonus_lifespan: i64,
    pub traits: Vec<String>,
    pub root_affinities: Vec<RootAffinityView>,
    pub daos: Vec<DaoEntryView>,
    pub professions: Vec<ProfessionEntryView>,
    pub inventory: Vec<InventoryItemView>,
    pub catalogs: AscensionCatalogs,
}

pub fn is_ascension_save(root: &Value) -> bool {
    let Some(obj) = root.as_object() else {
        return false;
    };
    obj.contains_key("Version")
        && obj.contains_key("Characters")
        && obj.contains_key("PlayerId")
        && (obj.contains_key("QiEra") || obj.contains_key("Map"))
}

/// Zero-copy expansion: reads ONLY the targeted concept entry instead of parsing the whole save!
pub fn expand_synced_ops(doc: &SaveDocument, ops: &[PatchOp]) -> Vec<PatchOp> {
    let mut expanded = Vec::with_capacity(ops.len());
    for op in ops {
        expanded.push(op.clone());
        if let PatchOp::Set { pointer, value, .. } = op {
            let parts: Vec<&str> = pointer.split('/').collect();
            if parts.len() == 5 && parts[1] == "Characters" && parts[3] == "Dao" {
                let char_id = parts[2];
                let dao_name = parts[4];
                if let Some(level) = val_to_f64(value) {
                    let levels = json!([level, level, level, level, level]);
                    let concept_ptr = format!("/Characters/{char_id}/Concepts/{dao_name}");
                    let existing_concept = doc.get_value(&concept_ptr).ok().flatten();

                    if let Some(existing) = existing_concept {
                        expanded.push(PatchOp::Set {
                            pointer: format!("{concept_ptr}/Levels"),
                            value: levels,
                            label: Some(format!("{dao_name} Concepts (auto-synced)")),
                        });
                        if level >= 15.0 && existing.get("Open").is_none() {
                            expanded.push(PatchOp::Set {
                                pointer: format!("{concept_ptr}/Open"),
                                value: json!(31),
                                label: Some(format!("{dao_name} Concept Unlock (auto-synced)")),
                            });
                        }
                    } else {
                        let concept_obj = if level >= 15.0 {
                            json!({ "Levels": levels, "Open": 31 })
                        } else {
                            json!({ "Levels": levels })
                        };
                        expanded.push(PatchOp::Set {
                            pointer: concept_ptr,
                            value: concept_obj,
                            label: Some(format!("{dao_name} Concepts (auto-synced)")),
                        });
                    }
                }
            }
        }
    }
    expanded
}

/// Ultra-fast zero-copy character extraction: reads ONLY top-level metadata + `/Characters/{PlayerId}`
/// (~8 KB) instead of parsing all 11,000+ NPCs in a 58 MB save!
pub fn extract_ascension_view(doc: &SaveDocument) -> Result<AscensionView> {
    let version = doc
        .get_value("/Version")?
        .as_ref()
        .and_then(val_to_i64)
        .unwrap_or(0);
    let version_supported = SUPPORTED_VERSIONS.contains(&version);

    let player_id_num = doc
        .get_value("/PlayerId")?
        .as_ref()
        .and_then(val_to_i64)
        .ok_or_else(|| SavewellError::Parse("Missing PlayerId".into()))?;
    let player_id = player_id_num.to_string();
    let player_pointer = format!("/Characters/{player_id}");

    let player = doc
        .get_value(&player_pointer)?
        .ok_or_else(|| SavewellError::PointerNotFound(player_pointer.clone()))?;

    let world_name = doc
        .get_value("/Name")?
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_else(|| "Unknown World".into());
    let qi_era = doc
        .get_value("/QiEra")?
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_else(|| "Normal".into());
    let total_months = doc
        .get_value("/Date/TotalMonths")
        .ok()
        .flatten()
        .as_ref()
        .and_then(val_to_i64)
        .unwrap_or(0);
    let year = (total_months / 12) + 1;

    let surname = player
        .get("Surname")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let given = player
        .get("GivenName")
        .and_then(Value::as_str)
        .unwrap_or("Unknown")
        .trim();
    let species = player
        .get("Species")
        .and_then(Value::as_str)
        .map(|s| s.to_string());

    let display_name = if !surname.is_empty() {
        format!("{surname} {given}")
    } else if let Some(sp) = &species {
        format!("{given} ({sp})")
    } else {
        given.to_string()
    };

    let attrs = player.get("Attributes");
    let attributes = AttributesView {
        strength: attrs
            .and_then(|a| a.get("Strength"))
            .and_then(val_to_i64)
            .unwrap_or(10),
        agility: attrs
            .and_then(|a| a.get("Agility"))
            .and_then(val_to_i64)
            .unwrap_or(10),
        constitution: attrs
            .and_then(|a| a.get("Constitution"))
            .and_then(val_to_i64)
            .unwrap_or(10),
        spirit: attrs
            .and_then(|a| a.get("Spirit"))
            .and_then(val_to_i64)
            .unwrap_or(10),
        comprehension: attrs
            .and_then(|a| a.get("Comprehension"))
            .and_then(val_to_i64)
            .unwrap_or(10),
        luck: attrs
            .and_then(|a| a.get("Luck"))
            .and_then(val_to_i64)
            .unwrap_or(10),
        charm: attrs
            .and_then(|a| a.get("Charm"))
            .and_then(val_to_i64)
            .unwrap_or(10),
    };

    let cult = player.get("Cultivation");
    let cultivation = CultivationView {
        realm: cult
            .and_then(|c| c.get("Realm"))
            .and_then(Value::as_str)
            .unwrap_or("Mortal")
            .to_string(),
        stage: cult
            .and_then(|c| c.get("Stage"))
            .and_then(val_to_i64)
            .unwrap_or(1),
        qi: cult
            .and_then(|c| c.get("Qi"))
            .and_then(val_to_f64)
            .unwrap_or(0.0),
        foundation: cult
            .and_then(|c| c.get("Foundation"))
            .and_then(val_to_f64)
            .unwrap_or(50.0),
        immortal_qi: cult
            .and_then(|c| c.get("ImmortalQi"))
            .and_then(val_to_f64)
            .unwrap_or(0.0),
    };

    let traits = player
        .get("Traits")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let root_affinities = player
        .get("Root")
        .and_then(|r| r.get("Affinities"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|a| RootAffinityView {
                    element: a
                        .get("Element")
                        .and_then(Value::as_str)
                        .unwrap_or("Metal")
                        .to_string(),
                    purity: a.get("Purity").and_then(val_to_i64).unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default();

    let mut daos: Vec<DaoEntryView> = player
        .get("Dao")
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .map(|(k, v)| DaoEntryView {
                    name: k.clone(),
                    level: val_to_f64(v).unwrap_or(0.0),
                })
                .collect()
        })
        .unwrap_or_default();
    daos.sort_by(|a, b| {
        b.level
            .partial_cmp(&a.level)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut professions: Vec<ProfessionEntryView> = player
        .get("Professions")
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .map(|(k, v)| ProfessionEntryView {
                    name: k.clone(),
                    level: v.get("Level").and_then(val_to_f64).unwrap_or(0.0),
                    union_tier: v.get("UnionTier").and_then(val_to_i64).unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default();
    professions.sort_by(|a, b| {
        b.level
            .partial_cmp(&a.level)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.name.cmp(&b.name))
    });

    let inventory: Vec<InventoryItemView> = player
        .get("Inventory")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(index, item)| InventoryItemView {
                    index,
                    id: item
                        .get("Id")
                        .map(|v| v.to_string().trim_matches('"').to_string())
                        .unwrap_or_default(),
                    name: item
                        .get("Name")
                        .and_then(Value::as_str)
                        .unwrap_or("Unnamed Item")
                        .to_string(),
                    kind: item
                        .get("Kind")
                        .and_then(Value::as_str)
                        .unwrap_or("Material")
                        .to_string(),
                    grade: item.get("Grade").and_then(val_to_i64).unwrap_or(1),
                    quality: item.get("Quality").and_then(val_to_f64).unwrap_or(0.5),
                    count: item.get("Count").and_then(val_to_i64).unwrap_or(1),
                    element: item
                        .get("Element")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string()),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(AscensionView {
        world_name,
        version,
        version_supported,
        qi_era,
        year,
        player_id,
        player_pointer,
        display_name,
        species,
        difficulty: player
            .get("Difficulty")
            .and_then(Value::as_str)
            .unwrap_or("Normal")
            .to_string(),
        alive: player.get("Alive").and_then(Value::as_bool).unwrap_or(true),
        physique_id: player
            .get("PhysiqueId")
            .and_then(Value::as_str)
            .unwrap_or("ordinary")
            .to_string(),
        fate: player
            .get("Fate")
            .and_then(Value::as_str)
            .unwrap_or("None")
            .to_string(),
        attributes,
        cultivation,
        spirit_stones: player.get("SpiritStones").and_then(val_to_i64).unwrap_or(0),
        dao_heart: player.get("DaoHeart").and_then(val_to_f64).unwrap_or(50.0),
        karma: player.get("Karma").and_then(val_to_f64).unwrap_or(0.0),
        fame: player.get("Fame").and_then(val_to_i64).unwrap_or(0),
        infamy: player.get("Infamy").and_then(val_to_i64).unwrap_or(0),
        bloodline_purity: player
            .get("BloodlinePurity")
            .and_then(val_to_f64)
            .unwrap_or(0.0),
        bonus_lifespan: player
            .get("BonusLifespan")
            .and_then(val_to_i64)
            .unwrap_or(0),
        traits,
        root_affinities,
        daos,
        professions,
        inventory,
        catalogs: catalogs(),
    })
}

pub fn annotate_warnings(diffs: &mut [DiffEntry]) {
    for d in diffs.iter_mut() {
        if d.pointer.ends_with("/Cultivation/Realm") || d.pointer.ends_with("/Cultivation/Stage") {
            d.warning = Some(
                "Changing Realm or Stage skips normal breakthrough events and quality rolls."
                    .into(),
            );
        } else if d.pointer.contains("/Attributes/") {
            if let Ok(n) = d.after_display.parse::<i64>() {
                if n > 200 {
                    d.warning = Some(
                        "Normal late-game characters rarely exceed 165; values above 200 are very overpowered."
                            .into(),
                    );
                } else if n < 1 {
                    d.warning = Some("Attributes below 1 may break character calculations.".into());
                }
            }
        } else if d.pointer.contains("/Dao/") {
            if let Ok(n) = d.after_display.parse::<f64>() {
                if !(0.0..=100.0).contains(&n) {
                    d.warning = Some("Dao comprehension is normally within 0 to 100.".into());
                }
            }
        } else if d.pointer.ends_with("/DaoHeart")
            || d.pointer.ends_with("/BloodlinePurity")
            || d.pointer.ends_with("/Cultivation/Foundation")
        {
            if let Ok(n) = d.after_display.parse::<f64>() {
                if !(0.0..=100.0).contains(&n) {
                    d.warning = Some("Expected range is 0 to 100.".into());
                }
            }
        }
    }
}

pub fn catalogs() -> AscensionCatalogs {
    AscensionCatalogs {
        elements: vec![
            "Metal",
            "Wood",
            "Water",
            "Fire",
            "Earth",
            "Wind",
            "Lightning",
            "Ice",
            "Neutral",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        realms: vec![
            RealmInfo {
                id: "Mortal".into(),
                label: "Mortal".into(),
                stages: 1,
                stage_base_qi: 60,
            },
            RealmInfo {
                id: "QiCondensation".into(),
                label: "Qi Condensation".into(),
                stages: 9,
                stage_base_qi: 233,
            },
            RealmInfo {
                id: "FoundationBuilding".into(),
                label: "Foundation Building".into(),
                stages: 4,
                stage_base_qi: 8_374,
            },
            RealmInfo {
                id: "GoldenCore".into(),
                label: "Golden Core".into(),
                stages: 4,
                stage_base_qi: 99_256,
            },
            RealmInfo {
                id: "NascentSoul".into(),
                label: "Nascent Soul".into(),
                stages: 4,
                stage_base_qi: 930_533,
            },
            RealmInfo {
                id: "DeityTransformation".into(),
                label: "Deity Transformation".into(),
                stages: 4,
                stage_base_qi: 8_142_166,
            },
            RealmInfo {
                id: "TrueImmortal".into(),
                label: "True Immortal".into(),
                stages: 4,
                stage_base_qi: 40_000_000,
            },
            RealmInfo {
                id: "GoldenImmortal".into(),
                label: "Golden Immortal".into(),
                stages: 4,
                stage_base_qi: 200_000_000,
            },
            RealmInfo {
                id: "WorldBearer".into(),
                label: "World Bearer".into(),
                stages: 4,
                stage_base_qi: 1_000_000_000,
            },
            RealmInfo {
                id: "WorldEmperor".into(),
                label: "World Emperor".into(),
                stages: 4,
                stage_base_qi: 5_000_000_000,
            },
            RealmInfo {
                id: "WorldSovereign".into(),
                label: "World Sovereign".into(),
                stages: 4,
                stage_base_qi: 25_000_000_000,
            },
            RealmInfo {
                id: "DaoAncestor".into(),
                label: "Dao Ancestor".into(),
                stages: 4,
                stage_base_qi: 125_000_000_000,
            },
        ],
        traits: vec![
            "Ambitious",
            "Cautious",
            "Compassionate",
            "Ruthless",
            "Arrogant",
            "Humble",
            "Greedy",
            "Honorable",
            "Treacherous",
            "Diligent",
            "Lazy",
            "Reclusive",
            "Lustful",
            "Vengeful",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        daos: vec![
            "Metal",
            "Wood",
            "Water",
            "Fire",
            "Earth",
            "Wind",
            "Lightning",
            "Ice",
            "Sword",
            "Body",
            "Space",
            "Yin",
            "Yang",
            "Karma",
            "Poison",
            "Sound",
            "Time",
            "Saber",
            "Spear",
            "Bow",
            "Illusion",
            "Soul",
            "Devouring",
            "Staff",
            "Hammer",
            "Whip",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        professions: vec![
            "Alchemy",
            "Forging",
            "Talismans",
            "Formations",
            "Puppetry",
            "Herbalism",
            "Divination",
            "Gu",
            "Taming",
            "Scholarship",
            "Cooking",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        difficulties: vec![
            "Normal",
            "Sandbox",
            "Easy",
            "Hard",
            "VeryHard",
            "Insane",
            "Impossible",
            "ChallengeTheHeavens",
            "DefyTheHeavensWill",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        fates: vec![
            "None",
            "LoneStar",
            "Emperor",
            "PeachBlossoms",
            "FatedOne",
            "LoversNeverJoined",
            "SwornEnemy",
            "SmoothRoad",
            "LateVessel",
            "Slaughter",
            "LuckyStar",
            "BorrowedLife",
            "NoFate",
            "Unenvied",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        physiques: vec![
            "ordinary",
            "spirit_sensitive",
            "innate_sword",
            "ice_soul",
            "dragon_vein",
            "five_phases",
            "overlord_body",
            "taiji_body",
            "nine_yang",
            "nine_yin",
            "frost_sovereign",
            "boundless_gale",
            "primordial_mountain",
            "myriad_thunder",
            "myriad_soul_vessel",
            "heavenly_devil_heart",
            "heavenly_dao_body",
            "undying_body",
            "chaos_body",
            "blood_demon_body",
            "bottomless_dantian",
            "heaven_defying_devil_body",
            "heaven_upholding_body",
            "thunder_sea",
            "myriad_dao_body",
            "great_dao_body",
            "dao_lord_body",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
    }
}

fn val_to_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
}

fn val_to_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_i64().map(|i| i as f64))
        .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
}
