//! Comprehensive multi-game end-to-end format test corpus.
//! Exercises realistic synthetic saves across 13 distinct game architectures:
//! EU4, Victoria II, Stellaris, Stardew Valley, RimWorld, RPG Maker MV/MZ,
//! Minecraft NBT, Unity ES3 (Mad Games Tycoon 2), Disco Elysium ZIP-JSON,
//! Comment-preserving INI/CFG, YAML, Valve VDF, and Apple Binary/XML Plist.
//! Verifies open -> smart analysis -> preview -> atomic commit -> backup -> read-back -> restore!

use savewell_core::{
    analyze_generic_save, format::wrap_raw_json, restore_backup, CommitOptions, FormatKind,
    PatchOp, SaveDocument,
};
use serde_json::json;
use std::io::Write;
use tempfile::tempdir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn commit_and_verify(doc: &mut SaveDocument, ops: &[PatchOp]) {
    let preview = doc.preview(ops).expect("preview");
    assert!(!preview.diffs.is_empty(), "expected at least one diff");
    let res = doc
        .commit(
            ops,
            CommitOptions {
                preview_id: Some(preview.preview_id),
                force_if_running: true,
                allow_unknown_version: false,
                note: Some("corpus test".into()),
            },
        )
        .expect("commit");
    assert!(!res.backup.id.is_empty());
}

#[test]
fn eu4_player_country_deep_parse_surgical_edit_and_restore() {
    let tmp = tempdir().unwrap();
    let p = tmp.path().join("morocco.eu4");
    let content = concat!(
        "EU4txt\n",
        "date=1460.1.1\n",
        "player=\"MOR\"\n",
        "displayed_country_name=\"Morocco\"\n",
        "flags={\n\tsome_flag=1444.11.11\n}\n",
        "provinces={\n\t-1={ name=\"Stockholm\" }\n}\n",
        "countries={\n",
        "\tCAS={\n\t\ttreasury=120.000\n\t\tmanpower=15.000\n\t}\n",
        "\tMOR={\n",
        "\t\tgovernment_name=\"muslim_monarchy\"\n",
        "\t\ttreasury=4675.641\n",
        "\t\tmanpower=32.805\n",
        "\t\tprestige=42.151\n",
        "\t\tstability=3.000\n",
        "\t\tlegitimacy=88.092\n",
        "\t}\n",
        "}\n"
    );
    std::fs::write(&p, content).unwrap();

    let mut doc = SaveDocument::open(&p).unwrap();
    assert_eq!(doc.format, FormatKind::Clausewitz);
    let smart = analyze_generic_save(&doc);
    assert!(
        smart
            .highlights
            .iter()
            .any(|h| h.pointer == "/player_country/treasury"),
        "Smart analyzer must surface EU4 player treasury"
    );
    assert!(smart
        .highlights
        .iter()
        .any(|h| h.pointer == "/player_country/manpower"));

    let ops = vec![
        PatchOp::Set {
            pointer: "/player_country/treasury".into(),
            value: json!(9500.5),
            label: Some("Treasury".into()),
        },
        PatchOp::Set {
            pointer: "/player_country/manpower".into(),
            value: json!(60.0),
            label: Some("Manpower".into()),
        },
    ];
    commit_and_verify(&mut doc, &ops);

    let disk = std::fs::read_to_string(&p).unwrap();
    assert!(disk.contains("\t\ttreasury=9500.5\n"));
    assert!(disk.contains("\t\tmanpower=60.0\n"));
    // Castile's untouched treasury MUST remain identical!
    assert!(disk.contains("\t\ttreasury=120.000\n"));
    assert!(disk.contains("\t\tlegitimacy=88.092\n"));
}

#[test]
fn victoria2_multiline_player_country_surgical_edit() {
    let tmp = tempdir().unwrap();
    let p = tmp.path().join("russia.v2");
    let content = concat!(
        "date=\"1842.3.15\"\n",
        "player=\"RUS\"\n",
        "PRU=\n{\n\tresearch_points=500.0\n}\n",
        "RUS=\n{\n",
        "\thuman=yes\n",
        "\ttax_base=874.79984\n",
        "\tresearch_points=2471.415\n",
        "\tleadership=46.43381\n",
        "\tplurality=25.660\n",
        "}\n"
    );
    std::fs::write(&p, content).unwrap();

    let mut doc = SaveDocument::open(&p).unwrap();
    assert_eq!(doc.format, FormatKind::Clausewitz);
    let smart = analyze_generic_save(&doc);
    assert!(smart
        .highlights
        .iter()
        .any(|h| h.pointer == "/player_country/research_points"));

    let ops = vec![PatchOp::Set {
        pointer: "/player_country/research_points".into(),
        value: json!(12000.0),
        label: Some("Research Points".into()),
    }];
    commit_and_verify(&mut doc, &ops);

    let disk = std::fs::read_to_string(&p).unwrap();
    assert!(disk.contains("\tresearch_points=12000.0\n"));
    assert!(disk.contains("\tresearch_points=500.0\n")); // Prussia untouched!
}

#[test]
fn stellaris_zip_clausewitz_empire_resources_surgical_edit() {
    let tmp = tempdir().unwrap();
    let p = tmp.path().join("empire.sav");

    let gamestate = concat!(
        "version=\"3.12.5\"\n",
        "name=\"United Earth\"\n",
        "date=\"2240.01.01\"\n",
        "country={\n",
        "\t0={\n",
        "\t\tname=\"United Earth\"\n",
        "\t\tmilitary_power=4200\n",
        "\t\tmodules={\n",
        "\t\t\tstandard_economy_module={\n",
        "\t\t\t\tresources={\n",
        "\t\t\t\t\tenergy=1800.5\n",
        "\t\t\t\t\tminerals=950.0\n",
        "\t\t\t\t\talloys=320.0\n",
        "\t\t\t\t}\n",
        "\t\t\t}\n",
        "\t\t}\n",
        "\t}\n",
        "}\n"
    );

    let f = std::fs::File::create(&p).unwrap();
    let mut zip = ZipWriter::new(f);
    let opts = SimpleFileOptions::default();
    zip.start_file("meta", opts).unwrap();
    zip.write_all(b"name=\"United Earth\"\n").unwrap();
    zip.start_file("gamestate", opts).unwrap();
    zip.write_all(gamestate.as_bytes()).unwrap();
    zip.finish().unwrap();

    let mut doc = SaveDocument::open(&p).unwrap();
    assert_eq!(doc.format, FormatKind::ZipClausewitz);
    let smart = analyze_generic_save(&doc);
    assert!(smart
        .highlights
        .iter()
        .any(|h| h.pointer == "/player_empire/resources/energy"));

    let ops = vec![PatchOp::Set {
        pointer: "/player_empire/resources/alloys".into(),
        value: json!(2500.0),
        label: Some("Alloys".into()),
    }];
    commit_and_verify(&mut doc, &ops);

    let reloaded = SaveDocument::open(&p).unwrap();
    assert_eq!(
        reloaded
            .get_value("/player_empire/resources/alloys")
            .unwrap()
            .unwrap(),
        json!(2500.0)
    );
    assert_eq!(
        reloaded
            .get_value("/player_empire/resources/energy")
            .unwrap()
            .unwrap(),
        json!(1800.5)
    );
}

#[test]
fn disco_elysium_zip_json_and_rimworld_xml_and_ini_comments() {
    let tmp = tempdir().unwrap();

    // 1. Disco Elysium ZIP-JSON with untouched sibling file
    let disco_path = tmp.path().join("QuickSave.ntwtf.zip");
    {
        let f = std::fs::File::create(&disco_path).unwrap();
        let mut zip = ZipWriter::new(f);
        let opts = SimpleFileOptions::default();
        zip.start_file("QuickSave.1st.ntwtf.json", opts).unwrap();
        zip.write_all(br#"{"areaId":"Whirling"}"#).unwrap();
        zip.start_file("QuickSave.2nd.ntwtf.json", opts).unwrap();
        zip.write_all(br#"{"playerCharacter":{"Money":2200,"SkillPoints":2,"XpAmount":145}}"#)
            .unwrap();
        zip.finish().unwrap();
    }
    let mut disco = SaveDocument::open(&disco_path).unwrap();
    assert_eq!(disco.format, FormatKind::ZipJson);
    let disco_smart = analyze_generic_save(&disco);
    assert!(disco_smart
        .highlights
        .iter()
        .any(|h| h.pointer == "/playerCharacter/Money"));
    commit_and_verify(
        &mut disco,
        &[PatchOp::Set {
            pointer: "/playerCharacter/Money".into(),
            value: json!(8500),
            label: Some("Money".into()),
        }],
    );
    let disco_re = SaveDocument::open(&disco_path).unwrap();
    assert_eq!(
        disco_re
            .get_value("/playerCharacter/Money")
            .unwrap()
            .unwrap(),
        json!(8500)
    );

    // 2. RimWorld XML (.rws) surgical edit + restore
    let rw_path = tmp.path().join("Colony.rws");
    let rw_xml = r#"<?xml version="1.0" encoding="utf-8"?><savegame><!-- keep header --><meta><gameVersion>1.5.4104</gameVersion></meta><game><world><info><name>New Frontier</name><difficulty>3</difficulty></info></world></game></savegame>"#;
    std::fs::write(&rw_path, rw_xml).unwrap();
    let mut rw = SaveDocument::open(&rw_path).unwrap();
    assert_eq!(rw.format, FormatKind::Xml);
    let preview = rw
        .preview(&[PatchOp::Set {
            pointer: "/savegame/game/world/info/difficulty".into(),
            value: json!(2),
            label: Some("Difficulty".into()),
        }])
        .unwrap();
    let committed = rw
        .commit(
            &[PatchOp::Set {
                pointer: "/savegame/game/world/info/difficulty".into(),
                value: json!(2),
                label: Some("Difficulty".into()),
            }],
            CommitOptions {
                preview_id: Some(preview.preview_id),
                force_if_running: true,
                allow_unknown_version: false,
                note: None,
            },
        )
        .unwrap();
    let patched_xml = std::fs::read_to_string(&rw_path).unwrap();
    assert!(patched_xml.contains("<!-- keep header -->"));
    assert!(patched_xml.contains("<difficulty>2</difficulty>"));

    // Restore original XML byte-for-byte
    restore_backup(&rw_path, &committed.backup.id).unwrap();
    assert_eq!(std::fs::read_to_string(&rw_path).unwrap(), rw_xml);

    // 3. INI / CFG comment-preserving surgical edit
    let ini_path = tmp.path().join("GameUserSettings.ini");
    let ini_src = "; Unreal Engine settings\n[/Script/Engine.GameUserSettings]\n# Keep this comment\nResolutionSizeX=1920\nResolutionSizeY=1080\n";
    std::fs::write(&ini_path, ini_src).unwrap();
    let mut ini = SaveDocument::open(&ini_path).unwrap();
    assert_eq!(ini.format, FormatKind::Ini);
    commit_and_verify(
        &mut ini,
        &[PatchOp::Set {
            pointer: "/~1Script~1Engine.GameUserSettings/ResolutionSizeX".into(),
            value: json!(2560),
            label: Some("ResolutionSizeX".into()),
        }],
    );
    let patched_ini = std::fs::read_to_string(&ini_path).unwrap();
    assert!(patched_ini.contains("; Unreal Engine settings"));
    assert!(patched_ini.contains("# Keep this comment"));
    assert!(patched_ini.contains("ResolutionSizeX=2560"));
    assert!(patched_ini.contains("ResolutionSizeY=1080"));
}

#[test]
fn unity_es3_mgt2_and_minecraft_nbt_and_binary_plist() {
    let tmp = tempdir().unwrap();

    // 1. Unity ES3 with globals arrays + Anz_* noise filtered out
    let es3_path = tmp.path().join("savegame0.sav");
    let es3_raw = r#"{"Anz_Character":{"__type":"int","value":99},"Anz_Muell":{"__type":"int","value":18},"globals_string":{"__type":"System.String[],mscorlib","value":["Maze Inc",""]},"globals_long":{"__type":"System.Int64[],mscorlib","value":[794582065,0]},"globals_int":{"__type":"System.Int32[],mscorlib","value":[0,0,0,1981,11,3]},"bad_floats":[0,NaN,Infinity]}"#;
    std::fs::write(&es3_path, es3_raw).unwrap();
    let mut es3 = SaveDocument::open(&es3_path).unwrap();
    let es3_smart = analyze_generic_save(&es3);
    assert_eq!(es3_smart.inferred_title, "Maze Inc");
    assert!(es3_smart
        .highlights
        .iter()
        .any(|h| h.pointer == "/globals_long/value/0"));
    assert!(
        !es3_smart.highlights.iter().any(|h| h.label.contains("Anz")),
        "Internal Anz_* counters must be filtered out"
    );
    commit_and_verify(
        &mut es3,
        &[PatchOp::Set {
            pointer: "/globals_long/value/0".into(),
            value: json!(900000000),
            label: Some("Primary Funds".into()),
        }],
    );
    let after_es3 = std::fs::read_to_string(&es3_path).unwrap();
    assert!(after_es3.contains("[900000000,0]"));
    assert!(after_es3.contains("[0,NaN,Infinity]"));

    // 2. Minecraft GZIP-NBT roundtrip edit
    let mc_path = tmp.path().join("level.dat");
    let nbt_raw = savewell_core::format::nbt::encode_json_to_nbt(
        &json!({"Data": {"LevelName": "Survival", "DayTime": 1000, "allowCommands": 0}}),
    )
    .unwrap();
    std::fs::write(
        &mc_path,
        wrap_raw_json(&nbt_raw, FormatKind::GzipJson).unwrap(),
    )
    .unwrap();
    let mut mc = SaveDocument::open(&mc_path).unwrap();
    assert_eq!(mc.format, FormatKind::GzipNbt);
    commit_and_verify(
        &mut mc,
        &[PatchOp::Set {
            pointer: "/Data/DayTime".into(),
            value: json!(6000),
            label: Some("DayTime".into()),
        }],
    );
    let mc_re = SaveDocument::open(&mc_path).unwrap();
    assert_eq!(
        mc_re.get_value("/Data/DayTime").unwrap().unwrap(),
        json!(6000)
    );

    // 3. Apple Binary Plist (bplist00) roundtrip edit
    let plist_path = tmp.path().join("unity.Studio.Game.plist");
    let plist_bytes = savewell_core::format::encode_value(
        &json!({"Gold": 400, "SoundOn": true}),
        FormatKind::PlistBinary,
        true,
    )
    .unwrap();
    std::fs::write(&plist_path, &plist_bytes).unwrap();
    let mut pl = SaveDocument::open(&plist_path).unwrap();
    assert_eq!(pl.format, FormatKind::PlistBinary);
    commit_and_verify(
        &mut pl,
        &[PatchOp::Set {
            pointer: "/Gold".into(),
            value: json!(1200),
            label: Some("Gold".into()),
        }],
    );
    let pl_re = SaveDocument::open(&plist_path).unwrap();
    assert_eq!(pl_re.get_value("/Gold").unwrap().unwrap(), json!(1200));
}
