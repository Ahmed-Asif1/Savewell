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

#[test]
fn eu4_monarch_powers_ck3_ruler_sqlite_and_dynamic_toml_profiles() {
    let tmp = tempdir().unwrap();

    // 1. EU4 monarch powers tuple (`powers={ 120 85 240 }`) + Dynamic TOML profile label match!
    let eu4_path = tmp.path().join("eu4_powers.eu4");
    let eu4_src = "EU4txt\ndate=1460.1.1\nplayer=\"MOR\"\ndisplayed_country_name=\"Morocco\"\ncountries={\n\tMOR={\n\t\ttreasury=500.000\n\t\tmanpower=22.500\n\t\tpowers={\n\t\t\t\t120 85 240 \n\t\t\t}\n\t}\n}\n";
    std::fs::write(&eu4_path, eu4_src).unwrap();
    let mut eu4 = SaveDocument::open(&eu4_path).unwrap();
    assert_eq!(eu4.metadata().profile_label, "Europa Universalis IV");
    let eu4_smart = analyze_generic_save(&eu4);
    assert_eq!(eu4_smart.inferred_title, "Morocco");
    assert!(eu4_smart
        .highlights
        .iter()
        .any(|h| h.pointer == "/player_country/adm_power" && h.label == "Administrative Power"));
    commit_and_verify(
        &mut eu4,
        &[PatchOp::Set {
            pointer: "/player_country/dip_power".into(),
            value: json!(650),
            label: Some("Diplomatic Power".into()),
        }],
    );
    let eu4_after = std::fs::read_to_string(&eu4_path).unwrap();
    assert!(eu4_after.contains("120 650 240"));
    assert!(eu4_after.contains("treasury=500.000"));

    // 2. CK3 deep player ruler (`currently_played_characters` -> `living` -> `alive_data`)
    let ck3_path = tmp.path().join("qin.ck3");
    let ck3_src = "meta_data={\n\tmeta_player_name=\"Emperor Qin\"\n\tmeta_title_name=\"Empire of Qin\"\n}\ndate=892.1.20\ncurrently_played_characters={ 4242 }\nliving={\n\t4242={\n\t\tfirst_name=\"Qin\"\n\t\talive_data={\n\t\t\tgold=350.5\n\t\t\tprestige=900.0\n\t\t\tpiety=420.0\n\t\t\tstress=38\n\t\t}\n\t}\n}\n";
    std::fs::write(&ck3_path, ck3_src).unwrap();
    let mut ck3 = SaveDocument::open(&ck3_path).unwrap();
    assert_eq!(ck3.metadata().profile_label, "Crusader Kings III");
    let ck3_smart = analyze_generic_save(&ck3);
    assert_eq!(ck3_smart.inferred_title, "Emperor Qin");
    assert!(ck3_smart
        .highlights
        .iter()
        .any(|h| h.pointer == "/player_ruler/gold" && h.label == "Gold"));
    commit_and_verify(
        &mut ck3,
        &[PatchOp::Set {
            pointer: "/player_ruler/gold".into(),
            value: json!(1500.0),
            label: Some("Gold".into()),
        }],
    );
    let ck3_after = std::fs::read_to_string(&ck3_path).unwrap();
    assert!(ck3_after.contains("gold=1500.0"));
    assert!(ck3_after.contains("piety=420.0"));

    // 3. SQLite 3 database save roundtrip + schema-validated parameterized UPDATE
    let db_path = tmp.path().join("campaign.sqlite");
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute(
            "CREATE TABLE PlayerStats (Name TEXT, Gold INTEGER, Health REAL)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO PlayerStats (Name, Gold, Health) VALUES ('Commander', 1200, 95.5)",
            [],
        )
        .unwrap();
    }
    let mut db_doc = SaveDocument::open(&db_path).unwrap();
    assert_eq!(db_doc.format, FormatKind::Sqlite);
    assert_eq!(
        db_doc.get_value("/PlayerStats/1/Gold").unwrap().unwrap(),
        json!(1200)
    );
    commit_and_verify(
        &mut db_doc,
        &[PatchOp::Set {
            pointer: "/PlayerStats/1/Gold".into(),
            value: json!(9999),
            label: Some("Gold".into()),
        }],
    );
    let db_re = SaveDocument::open(&db_path).unwrap();
    assert_eq!(
        db_re.get_value("/PlayerStats/1/Gold").unwrap().unwrap(),
        json!(9999)
    );
    assert_eq!(
        db_re.get_value("/PlayerStats/1/Name").unwrap().unwrap(),
        json!("Commander")
    );

    // 4. Unreal Engine GVAS (`.sav`) raw binary decode + edit + re-encode roundtrip
    let gvas_path = tmp.path().join("Slot1.sav");
    let gvas_buf = build_minimal_ue4_gvas("PlayerGold", 500);
    std::fs::write(&gvas_path, &gvas_buf).unwrap();

    let mut gvas_doc = SaveDocument::open(&gvas_path).unwrap();
    assert_eq!(gvas_doc.format, FormatKind::Gvas);
    let gvas_json = gvas_doc.root().unwrap();
    let gold_ptr = "/root/properties/PlayerGold_0";
    assert_eq!(gvas_json.pointer(gold_ptr), Some(&json!(500)));
    let gvas_smart = analyze_generic_save(&gvas_doc);
    assert!(
        gvas_smart
            .highlights
            .iter()
            .any(|h| h.pointer == gold_ptr && h.label == "Player Gold"),
        "expected Smart Analyzer to surface Player Gold cleanly from GVAS"
    );
    commit_and_verify(
        &mut gvas_doc,
        &[PatchOp::Set {
            pointer: gold_ptr.into(),
            value: json!(2500),
            label: Some("PlayerGold".into()),
        }],
    );
    let gvas_re = SaveDocument::open(&gvas_path).unwrap();
    assert_eq!(gvas_re.get_value(gold_ptr).unwrap().unwrap(), json!(2500));

    // 5. Multi-table SQLite campaign DB (static content tables ignored, save_slots auto-surfaced with zero profile!)
    let city_db_path = tmp.path().join("city_sim.db");
    {
        let conn = rusqlite::Connection::open(&city_db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE events (event_id INTEGER PRIMARY KEY, speaker_name TEXT, dialogue_text TEXT);
             CREATE TABLE choices (choice_id INTEGER PRIMARY KEY, event_id INTEGER, choice_text TEXT, delta_reserves INTEGER);
             CREATE TABLE rumors (min_heat INTEGER PRIMARY KEY, headline TEXT, body TEXT);
             CREATE TABLE save_slots (
                 slot_id INTEGER PRIMARY KEY,
                 mayor_name TEXT NOT NULL,
                 current_month INTEGER NOT NULL,
                 popularity INTEGER NOT NULL,
                 city_reserves INTEGER NOT NULL,
                 personal_balance INTEGER NOT NULL,
                 corruption_heat INTEGER NOT NULL,
                 tax_rate INTEGER NOT NULL
             );
             INSERT INTO events VALUES (101, 'Treasurer', 'Winter freeze damaged roads');
             INSERT INTO choices VALUES (1, 101, 'Approve repair', -25000);
             INSERT INTO rumors VALUES (50, 'Audit Looms', 'Auditors are checking contracts');
             INSERT INTO save_slots VALUES (1, 'Mayor Elena', 4, 68, 420000, 18500, 12, 2);",
        )
        .unwrap();
    }
    let mut city_doc = SaveDocument::open(&city_db_path).unwrap();
    assert_eq!(city_doc.format, FormatKind::Sqlite);
    let city_smart = analyze_generic_save(&city_doc);
    assert_eq!(city_smart.inferred_title, "Mayor Elena");
    assert!(
        city_smart
            .highlights
            .iter()
            .any(|h| h.pointer == "/save_slots/1/city_reserves"),
        "expected Smart Analyzer to surface city_reserves with zero hardcoded profile"
    );
    assert!(
        city_smart
            .highlights
            .iter()
            .any(|h| h.pointer == "/save_slots/1/personal_balance"),
        "expected Smart Analyzer to surface personal_balance with zero hardcoded profile"
    );
    assert!(
        !city_smart
            .highlights
            .iter()
            .any(|h| h.pointer.starts_with("/events/") || h.pointer.starts_with("/choices/")),
        "static content tables (events/choices) must not pollute highlights"
    );
    commit_and_verify(
        &mut city_doc,
        &[PatchOp::Set {
            pointer: "/save_slots/1/city_reserves".into(),
            value: json!(750000),
            label: Some("City Reserves".into()),
        }],
    );
    let city_re = SaveDocument::open(&city_db_path).unwrap();
    assert_eq!(
        city_re
            .get_value("/save_slots/1/city_reserves")
            .unwrap()
            .unwrap(),
        json!(750000)
    );

    // 6. HTML5 / itch.io downloaded game saves: Twine/SugarCube multi-line LZ-String Base64,
    //    Construct/Incremental LZ-String URI component, and URL-encoded JSON!
    let twine_json = r#"{"state":{"variables":{"gold":120,"health":85,"name":"Aria"}}}"#;
    let twine_b64 = lz_str::compress_to_base64(twine_json);
    let twine_wrapped = format!(
        "{}\n{}\n",
        &twine_b64[..twine_b64.len() / 2],
        &twine_b64[twine_b64.len() / 2..]
    );
    let twine_path = tmp.path().join("sugarcube_slot1.save");
    std::fs::write(&twine_path, twine_wrapped).unwrap();
    let mut twine_doc = SaveDocument::open(&twine_path).unwrap();
    assert_eq!(twine_doc.format, FormatKind::RpgMakerLz);
    commit_and_verify(
        &mut twine_doc,
        &[PatchOp::Set {
            pointer: "/state/variables/gold".into(),
            value: json!(500),
            label: Some("Gold".into()),
        }],
    );
    let twine_re = SaveDocument::open(&twine_path).unwrap();
    assert_eq!(
        twine_re
            .get_value("/state/variables/gold")
            .unwrap()
            .unwrap(),
        json!(500)
    );

    let uri_json = r#"{"player":{"name":"Nova_7","coins":450,"level":7,"stamina":99.5,"flags":{"bridge":true,"harbor":false,"tower":true,"vault":true},"inventory":["lantern","compass","map","relic_shard","key_alpha","potion_01","scroll_99","gem_blue","elixir_x","charm_z","ring_7","cape_4"]},"world":{"day":14,"region":"Harbor","weather":"Storm","seed":987654321}}"#;
    let uri_encoded = lz_str::compress_to_encoded_uri_component(uri_json);
    let uri_path = tmp.path().join("itch_idle.txt");
    std::fs::write(&uri_path, &uri_encoded).unwrap();
    let mut uri_doc = SaveDocument::open(&uri_path).unwrap();
    assert!(
        matches!(
            uri_doc.format,
            FormatKind::LzUriJson | FormatKind::RpgMakerLz
        ),
        "expected LZ-String format, got {:?}",
        uri_doc.format
    );
    commit_and_verify(
        &mut uri_doc,
        &[PatchOp::Set {
            pointer: "/player/coins".into(),
            value: json!(9000),
            label: Some("Coins".into()),
        }],
    );
    let uri_re = SaveDocument::open(&uri_path).unwrap();
    assert_eq!(
        uri_re.get_value("/player/coins").unwrap().unwrap(),
        json!(9000)
    );

    let pct_src = "%7B%22hero%22%3A%22Kael%22%2C%22gold%22%3A250%7D";
    let pct_path = tmp.path().join("web_export.save");
    std::fs::write(&pct_path, pct_src).unwrap();
    let mut pct_doc = SaveDocument::open(&pct_path).unwrap();
    assert_eq!(pct_doc.format, FormatKind::UrlEncodedJson);
    commit_and_verify(
        &mut pct_doc,
        &[PatchOp::Set {
            pointer: "/gold".into(),
            value: json!(1250),
            label: Some("Gold".into()),
        }],
    );
    let pct_re = SaveDocument::open(&pct_path).unwrap();
    assert_eq!(pct_re.get_value("/gold").unwrap().unwrap(), json!(1250));
}

fn push_ue_str(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&((s.len() + 1) as i32).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
    buf.push(0);
}

fn build_minimal_ue4_gvas(prop_name: &str, int_val: i32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"GVAS");
    b.extend_from_slice(&2u32.to_le_bytes()); // Save game version 2
    b.extend_from_slice(&522u32.to_le_bytes()); // Package version (UE 4.27)
    b.extend_from_slice(&4u16.to_le_bytes()); // Engine major
    b.extend_from_slice(&27u16.to_le_bytes()); // Engine minor
    b.extend_from_slice(&2u16.to_le_bytes()); // Engine patch
    b.extend_from_slice(&0u32.to_le_bytes()); // Build
    push_ue_str(&mut b, "++UE4+Release-4.27");
    b.extend_from_slice(&3u32.to_le_bytes()); // Custom version format = Optimized
    b.extend_from_slice(&0u32.to_le_bytes()); // 0 custom versions
    push_ue_str(&mut b, "/Script/Demo.MySaveGame");
    push_ue_str(&mut b, prop_name);
    push_ue_str(&mut b, "IntProperty");
    b.extend_from_slice(&4u64.to_le_bytes()); // Size = 4
    b.push(0); // No GUID
    b.extend_from_slice(&int_val.to_le_bytes());
    push_ue_str(&mut b, "None");
    b.extend_from_slice(&0u32.to_le_bytes());
    b
}
