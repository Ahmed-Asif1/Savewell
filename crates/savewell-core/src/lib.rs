#[cfg(feature = "os")]
pub mod backup;
pub mod compare;
#[cfg(feature = "os")]
pub mod discovery;
pub mod document;
pub mod error;
pub mod format;
#[cfg(feature = "os")]
pub mod guard;
pub mod patch;
pub mod profile;
pub mod recipe;
pub mod smart;
pub mod surgical;

#[cfg(feature = "os")]
pub use backup::{
    backup_dir_for, backup_root_dir, blake3_hex, create_backup, list_backups, restore_backup,
    BackupEntry,
};
pub use compare::{compare_values, CompareChange};
#[cfg(feature = "os")]
pub use discovery::{
    add_custom_folder, discover_ascension_dir, discover_known_saves, list_custom_folders,
    record_recent_file, remove_custom_folder_matching, remove_recent_file, DiscoveredSave,
};
#[cfg(feature = "os")]
pub use document::CommitResult;
pub use document::{CommitOptions, SaveDocument, SaveMetadata, SearchHit, TreeNodeSummary};
pub use error::{Result, SavewellError};
pub use format::FormatKind;
#[cfg(feature = "os")]
pub use guard::{approve_agent_folder, approved_agent_folders, verify_path_allowed};
pub use patch::{parse_cli_value, DiffEntry, PatchOp, PatchPreview};
pub use profile::ascension::{extract_ascension_view, AscensionView};
#[cfg(feature = "os")]
pub use profile::dynamic::save_dynamic_profile;
pub use profile::dynamic::{DynamicProfile, ProfileFieldDef};
pub use profile::ProfileId;
pub use recipe::Recipe;
pub use smart::{analyze_generic_save, SmartField, SmartSummary};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{decode_bytes, wrap_raw_json};
    use crate::surgical::{apply_surgical_patches, is_unsafe_js_int};
    use serde_json::json;
    use std::path::{Path, PathBuf};

    #[test]
    fn surgical_patch_leaves_every_untouched_byte_identical() {
        let original = br#"{"Version":40,"Seed":1888648095658479075,"Rng":{"State":10762199887621004155,"Inc":109},"Note":"Black Heart\u0027s Blade","QiEra":"Flourishing","PlayerId":301,"Characters":{"301":{"Id":301,"GivenName":"Haoxuan","Attributes":{"Strength":78,"Comprehension":36},"Cultivation":{"Realm":"QiCondensation","Stage":1,"Qi":59.438606026559135}}}}"#;

        let ops = vec![PatchOp::Set {
            pointer: "/Characters/301/Attributes/Comprehension".into(),
            value: json!(58),
            label: Some("Comprehension".into()),
        }];

        let patched = apply_surgical_patches(original, &ops).unwrap();

        let pos = std::str::from_utf8(original)
            .unwrap()
            .find("\"Comprehension\":36")
            .unwrap()
            + "\"Comprehension\":".len();
        assert_eq!(&original[..pos], &patched[..pos]);
        assert_eq!(&patched[pos..pos + 2], b"58");
        assert_eq!(&original[pos + 2..], &patched[pos + 2..]);
        let patched_str = std::str::from_utf8(&patched).unwrap();
        assert!(patched_str.contains(r"Black Heart\u0027s Blade"));
        assert!(patched_str.contains("1888648095658479075"));
        assert!(patched_str.contains("10762199887621004155"));
        assert!(patched_str.contains("59.438606026559135"));
    }

    #[test]
    fn surgical_insert_omitted_key_and_dao_concept_sync() {
        let original = br#"{"Version":40,"QiEra":"Flourishing","PlayerId":301,"Characters":{"301":{"Id":301,"GivenName":"Haoxuan"}}}"#;
        let doc = SaveDocument::from_bytes(PathBuf::from("test.json"), original).unwrap();
        let ops = vec![
            PatchOp::Set {
                pointer: "/Characters/301/SpiritStones".into(),
                value: json!(25000),
                label: Some("Spirit Stones".into()),
            },
            PatchOp::Set {
                pointer: "/Characters/301/Dao/Lightning".into(),
                value: json!(18.5),
                label: Some("Lightning Dao".into()),
            },
        ];
        let expanded = doc.expand_ops(&ops);
        let (encoded, _, _, surgical_used) = doc.encode_patched_bytes(&expanded).unwrap();
        assert!(surgical_used);

        let reloaded = SaveDocument::from_bytes(PathBuf::from("test.json"), &encoded).unwrap();
        assert_eq!(
            reloaded
                .get_value("/Characters/301/SpiritStones")
                .unwrap()
                .unwrap()
                .as_i64(),
            Some(25000)
        );
        assert_eq!(
            reloaded
                .get_value("/Characters/301/Dao/Lightning")
                .unwrap()
                .unwrap()
                .as_f64(),
            Some(18.5)
        );
        assert_eq!(
            reloaded
                .get_value("/Characters/301/Concepts/Lightning/Open")
                .unwrap()
                .unwrap()
                .as_i64(),
            Some(31)
        );
    }

    #[test]
    fn base64_and_utf16_json_formats_roundtrip() {
        let raw = br#"{"gold":500,"hero_name":"Aria"}"#;

        let b64 = wrap_raw_json(raw, FormatKind::Base64Json).unwrap();
        let dec_b64 = decode_bytes(&b64, Path::new("save.dat")).unwrap();
        assert_eq!(dec_b64.format, FormatKind::Base64Json);

        let b64_gz = wrap_raw_json(raw, FormatKind::Base64GzipJson).unwrap();
        let dec_b64_gz = decode_bytes(&b64_gz, Path::new("save.sav")).unwrap();
        assert_eq!(dec_b64_gz.format, FormatKind::Base64GzipJson);

        let u16 = wrap_raw_json(raw, FormatKind::Utf16Json).unwrap();
        let dec_u16 = decode_bytes(&u16, Path::new("save.json")).unwrap();
        assert_eq!(dec_u16.format, FormatKind::Utf16Json);
    }

    #[test]
    fn clausewitz_and_zip_json_roundtrip() {
        let pdx = b"EU4txt\ndate=1460.5.12\nplayer=\"MOR\"\ntreasury=450.5\n";
        let doc = SaveDocument::from_bytes(PathBuf::from("test.eu4"), pdx).unwrap();
        assert_eq!(doc.format, FormatKind::Clausewitz);
        assert_eq!(doc.get_value("/player").unwrap().unwrap(), json!("MOR"));

        let ops = vec![PatchOp::Set {
            pointer: "/treasury".into(),
            value: json!(900.0),
            label: Some("Treasury".into()),
        }];
        let (encoded, _, _, surgical) = doc.encode_patched_bytes(&ops).unwrap();
        assert!(surgical);
        let text = String::from_utf8(encoded).unwrap();
        assert!(text.contains("treasury=900"));
        assert!(text.contains("player=\"MOR\""));
    }

    #[test]
    fn rejects_corrupted_gzip_and_truncated_json() {
        let bad_gzip = [0x1F, 0x8B, 0x08, 0x00, 0xFF, 0xFF, 0x00];
        assert!(decode_bytes(&bad_gzip, Path::new("broken.save")).is_err());

        let truncated = br#"{"Version":40,"Characters":{"301":{"Id":301"#;
        assert!(decode_bytes(truncated, Path::new("trunc.json")).is_err());
    }

    #[test]
    fn large_64bit_int_detection_and_stale_preview_guard() {
        assert!(is_unsafe_js_int("1888648095658479075"));
        assert!(is_unsafe_js_int("10762199887621004155"));
        assert!(!is_unsafe_js_int("25000"));
        assert!(!is_unsafe_js_int("59.438606026559135"));

        let tmp = tempfile::tempdir().unwrap();
        let save_path = tmp.path().join("guard_test.save");
        let raw = br#"{"Version":40,"QiEra":"Flourishing","PlayerId":301,"Characters":{"301":{"Id":301,"Attributes":{"Strength":50}}}}"#;
        let gz = wrap_raw_json(raw, FormatKind::GzipJson).unwrap();
        std::fs::write(&save_path, &gz).unwrap();

        let mut doc = SaveDocument::open(&save_path).unwrap();
        let ops = vec![PatchOp::Set {
            pointer: "/Characters/301/Attributes/Strength".into(),
            value: json!(60),
            label: Some("Strength".into()),
        }];
        let preview = doc.preview(&ops).unwrap();

        let modified = br#"{"Version":40,"QiEra":"Flourishing","PlayerId":301,"Characters":{"301":{"Id":301,"Attributes":{"Strength":51}}}}"#;
        std::fs::write(
            &save_path,
            wrap_raw_json(modified, FormatKind::GzipJson).unwrap(),
        )
        .unwrap();

        let err = doc
            .commit(
                &ops,
                CommitOptions {
                    preview_id: Some(preview.preview_id),
                    force_if_running: true,
                    allow_unknown_version: false,
                    note: None,
                },
            )
            .unwrap_err();
        assert!(matches!(err, SavewellError::StalePreview));
    }

    #[test]
    fn compare_two_saves_and_recipe_toml() {
        let a: serde_json::Value =
            serde_json::from_str(r#"{"Player":{"Gold":100,"Health":50}}"#).unwrap();
        let b: serde_json::Value =
            serde_json::from_str(r#"{"Player":{"Gold":125,"Health":50,"Mana":10}}"#).unwrap();
        let changes = compare_values(&a, &b, 50);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].pointer, "/Player/Gold");
        assert_eq!(changes[1].pointer, "/Player/Mana");

        let recipe_toml = r#"
name = "Gentle Early Boost"
game = "ascension-sandbox"
description = "Moderate start without skipping realms"

[[edits]]
label = "Spirit Stones"
pointer = "/Characters/{player_id}/SpiritStones"
value = 25000
"#;
        let recipe = Recipe::parse_toml(recipe_toml).unwrap();
        let ops = recipe.to_patch_ops(Some("301")).unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].pointer(), "/Characters/301/SpiritStones");
    }

    #[test]
    fn unity_es3_surgical_patch_and_smart_summary() {
        let es3 = br#"{"__type":"SaveData","companyName":"Starlight Studio","money":125000,"year":1984,"stats":[0,NaN,Infinity,42]}"#;
        let doc = SaveDocument::from_bytes(PathBuf::from("savegame2.sav"), es3).unwrap();
        assert_eq!(doc.format, FormatKind::UnityEs3Json);

        let smart = analyze_generic_save(&doc);
        assert_eq!(smart.inferred_title, "Starlight Studio");
        assert!(smart.highlights.iter().any(|h| h.pointer == "/money"));

        let ops = vec![PatchOp::Set {
            pointer: "/money".into(),
            value: json!(250000),
            label: Some("Money".into()),
        }];
        let (encoded, _, _, surgical) = doc.encode_patched_bytes(&ops).unwrap();
        assert!(surgical);
        let text = String::from_utf8(encoded).unwrap();
        assert!(text.contains("\"money\":250000"));
        assert!(text.contains("[0,NaN,Infinity,42]"));
    }

    #[test]
    fn xml_stardew_surgical_byte_exact_and_smart_analysis() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?><SaveGame><!-- untouched comment --><player><name>Robin</name><farmName>Meadow</farmName><money>1500</money><health>100</health></player><dayOfMonth>14</dayOfMonth><year>2</year></SaveGame>"#;
        let doc = SaveDocument::from_bytes(PathBuf::from("Meadow_123"), xml.as_bytes()).unwrap();
        assert_eq!(doc.format, FormatKind::Xml);

        let smart = analyze_generic_save(&doc);
        assert!(smart
            .highlights
            .iter()
            .any(|h| h.pointer == "/SaveGame/player/money"));
        assert!(smart
            .highlights
            .iter()
            .any(|h| h.pointer == "/SaveGame/player/health"));

        let ops = vec![PatchOp::Set {
            pointer: "/SaveGame/player/money".into(),
            value: json!(5000),
            label: Some("Money".into()),
        }];
        let (encoded, _, _, surgical) = doc.encode_patched_bytes(&ops).unwrap();
        assert!(surgical);
        let out = String::from_utf8(encoded).unwrap();
        assert!(out.contains("<!-- untouched comment -->"));
        assert!(out.contains("<money>5000</money>"));
        assert!(out.contains("<farmName>Meadow</farmName>"));
    }

    #[test]
    fn rpgmaker_lz_yaml_vdf_plist_nbt_roundtrips() {
        // 1. RPG Maker MV/MZ .rpgsave (LZ-String Base64 JSON)
        let rpg_json = r#"{"party":{"_gold":500,"_steps":42},"system":{"versionId":123}}"#;
        let packed = lz_str::compress_to_base64(rpg_json);
        let rpg_doc =
            SaveDocument::from_bytes(PathBuf::from("file1.rpgsave"), packed.as_bytes()).unwrap();
        assert_eq!(rpg_doc.format, FormatKind::RpgMakerLz);
        let rpg_ops = vec![PatchOp::Set {
            pointer: "/party/_gold".into(),
            value: json!(2500),
            label: Some("Gold".into()),
        }];
        let (rpg_out, _, _, rpg_surg) = rpg_doc.encode_patched_bytes(&rpg_ops).unwrap();
        assert!(rpg_surg);
        let rpg_reloaded =
            SaveDocument::from_bytes(PathBuf::from("file1.rpgsave"), &rpg_out).unwrap();
        assert_eq!(
            rpg_reloaded.get_value("/party/_gold").unwrap().unwrap(),
            json!(2500)
        );

        // 2. YAML
        let yaml_src = b"player:\n  name: Kael\n  gold: 300\n";
        let yaml_doc = SaveDocument::from_bytes(PathBuf::from("save.yaml"), yaml_src).unwrap();
        assert_eq!(yaml_doc.format, FormatKind::Yaml);
        let yaml_ops = vec![PatchOp::Set {
            pointer: "/player/gold".into(),
            value: json!(900),
            label: Some("Gold".into()),
        }];
        let (yaml_out, _, _, _) = yaml_doc.encode_patched_bytes(&yaml_ops).unwrap();
        let yaml_re = SaveDocument::from_bytes(PathBuf::from("save.yaml"), &yaml_out).unwrap();
        assert_eq!(
            yaml_re.get_value("/player/gold").unwrap().unwrap(),
            json!(900)
        );

        // 3. Valve VDF
        let vdf_src = b"\"AppState\"\n{\n\t// keep comment\n\t\"name\"\t\t\"Demo\"\n\t\"StateFlags\"\t\t\"4\"\n}\n";
        let vdf_doc = SaveDocument::from_bytes(PathBuf::from("app.acf"), vdf_src).unwrap();
        assert_eq!(vdf_doc.format, FormatKind::Vdf);
        let vdf_ops = vec![PatchOp::Set {
            pointer: "/AppState/StateFlags".into(),
            value: json!("6"),
            label: Some("StateFlags".into()),
        }];
        let (vdf_out, _, _, vdf_surg) = vdf_doc.encode_patched_bytes(&vdf_ops).unwrap();
        assert!(vdf_surg);
        let vdf_str = String::from_utf8(vdf_out).unwrap();
        assert!(vdf_str.contains("// keep comment"));
        assert!(vdf_str.contains("\"StateFlags\"\t\t\"6\""));

        // 4. Apple XML Plist
        let plist_src = br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>Coins</key><integer>120</integer></dict></plist>"#;
        let pl_doc =
            SaveDocument::from_bytes(PathBuf::from("unity.demo.plist"), plist_src).unwrap();
        assert_eq!(pl_doc.format, FormatKind::PlistXml);
        assert_eq!(pl_doc.get_value("/Coins").unwrap().unwrap(), json!(120));

        // 5. Minecraft GZIP-NBT
        let nbt_bytes =
            fastnbt::to_bytes(&json!({"Data": {"DayTime": 6000, "LevelName": "Alpine"}})).unwrap();
        let gz_nbt = wrap_raw_json(&nbt_bytes, FormatKind::GzipJson).unwrap();
        let nbt_doc = SaveDocument::from_bytes(PathBuf::from("level.dat"), &gz_nbt).unwrap();
        assert_eq!(nbt_doc.format, FormatKind::GzipNbt);
        assert_eq!(
            nbt_doc.get_value("/Data/LevelName").unwrap().unwrap(),
            json!("Alpine")
        );
    }

    #[cfg(feature = "os")]
    #[test]
    fn guard_rejects_parent_dir_path_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        let allowed_dir = tmp.path().join("approved");
        std::fs::create_dir_all(&allowed_dir).unwrap();
        let good = allowed_dir.join("game.save");
        std::fs::write(&good, b"{}").unwrap();
        assert!(verify_path_allowed(&good, std::slice::from_ref(&allowed_dir)).is_ok());

        let traversal = allowed_dir.join("..").join("secret.txt");
        assert!(verify_path_allowed(&traversal, std::slice::from_ref(&allowed_dir)).is_err());

        let outside = tmp.path().join("outside.save");
        std::fs::write(&outside, b"{}").unwrap();
        assert!(verify_path_allowed(&outside, &[allowed_dir]).is_err());
    }
}
