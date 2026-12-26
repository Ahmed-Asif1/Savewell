use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, Stdio};

#[test]
fn mcp_enforces_folder_allowlist_preview_token_and_byte_exact_surgical_edits() {
    let temp_dir = tempfile::tempdir().unwrap();
    let outside_dir = tempfile::tempdir().unwrap();

    // Realistic synthetic fixture with escaped \u0027, 64-bit u64 seeds, and high-precision float
    let raw_json = br#"{"Version":40,"Seed":1888648095658479075,"Rng":{"State":10762199887621004155,"Inc":109},"Title":"Azure\u0027s Edge","QiEra":"Flourishing","Name":"Shu","PlayerId":301,"Characters":{"301":{"Id":301,"GivenName":"Haoxuan","Attributes":{"Strength":78,"Comprehension":36},"Root":{"Affinities":[{"Purity":62}]},"Cultivation":{"Realm":"QiCondensation","Stage":1,"Qi":59.438606026559135}}}}"#;
    let gz = savewell_core::format::wrap_raw_json(raw_json, savewell_core::FormatKind::GzipJson)
        .unwrap();

    let save_path = temp_dir.path().join("sample.save");
    let outside_path = outside_dir.path().join("forbidden.save");
    std::fs::write(&save_path, &gz).unwrap();
    std::fs::write(&outside_path, &gz).unwrap();

    let bin = env!("CARGO_BIN_EXE_savewell");
    let mut child = Command::new(bin)
        .arg("mcp")
        .arg("--allow-folder")
        .arg(temp_dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn savewell mcp");

    // Step 1: initialize, list tools, verify outside folder is blocked, get preview_id
    let ops = json!([
        {"op":"set","pointer":"/Characters/301/Attributes/Comprehension","value":58,"label":"Comprehension"}
    ]);

    {
        let stdin = child.stdin.as_mut().unwrap();
        let reqs = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
            // Must refuse outside_path
            json!({
                "jsonrpc":"2.0","id":3,"method":"tools/call",
                "params":{"name":"inspect_save","arguments":{"path": outside_path.to_string_lossy()}}
            }),
            // Preview inside allowed folder
            json!({
                "jsonrpc":"2.0","id":4,"method":"tools/call",
                "params":{"name":"preview_patch","arguments":{"path": save_path.to_string_lossy(),"ops": ops}}
            }),
            // Must refuse bad preview_id
            json!({
                "jsonrpc":"2.0","id":5,"method":"tools/call",
                "params":{"name":"apply_patch","arguments":{"path": save_path.to_string_lossy(),"preview_id":"bad_token","ops": ops}}
            }),
        ];
        for r in reqs {
            writeln!(stdin, "{}", serde_json::to_string(&r).unwrap()).unwrap();
        }
    }

    let out1 = child.wait_with_output().unwrap();
    assert!(out1.status.success());
    let lines: Vec<Value> = String::from_utf8(out1.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 13);
    assert_eq!(lines[2]["result"]["isError"], true); // outside folder blocked!
    assert_eq!(lines[4]["result"]["isError"], true); // bad preview_id rejected!

    let preview_envelope: Value =
        serde_json::from_str(lines[3]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let preview_id = preview_envelope["payload"]["preview_id"]
        .as_str()
        .unwrap()
        .to_string();

    // Step 2: apply with real preview_id
    let mut child2 = Command::new(bin)
        .arg("mcp")
        .arg("--allow-folder")
        .arg(temp_dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child2.stdin.as_mut().unwrap();
        let apply_req = json!({
            "jsonrpc":"2.0","id":6,"method":"tools/call",
            "params":{
                "name":"apply_patch",
                "arguments":{
                    "path": save_path.to_string_lossy(),
                    "preview_id": preview_id,
                    "ops": ops,
                    "force_if_running": true,
                    "note": "Agent harness test"
                }
            }
        });
        writeln!(stdin, "{}", serde_json::to_string(&apply_req).unwrap()).unwrap();
    }
    let out2 = child2.wait_with_output().unwrap();
    assert!(out2.status.success());
    let apply_resp: Value =
        serde_json::from_str(String::from_utf8(out2.stdout).unwrap().trim()).unwrap();
    assert!(apply_resp["result"].get("isError").is_none());

    // Verify BYTE-EXACT surgical patch: unpack gzip and prove ONLY the 2 bytes "36" -> "58" changed!
    let new_gz = std::fs::read(&save_path).unwrap();
    let mut unpacked = Vec::new();
    GzDecoder::new(&new_gz[..])
        .read_to_end(&mut unpacked)
        .unwrap();
    let pos = std::str::from_utf8(raw_json)
        .unwrap()
        .find("\"Comprehension\":36")
        .unwrap()
        + "\"Comprehension\":".len();
    assert_eq!(&raw_json[..pos], &unpacked[..pos]);
    assert_eq!(&unpacked[pos..pos + 2], b"58");
    assert_eq!(&raw_json[pos + 2..], &unpacked[pos + 2..]);

    // Verify backup was NOT created inside save folder (zero menu pollution!)
    let files_in_save_dir: Vec<_> = std::fs::read_dir(temp_dir.path())
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(files_in_save_dir.len(), 1);

    // Verify restore works cleanly
    let backups = savewell_core::list_backups(&save_path).unwrap();
    assert!(!backups.is_empty());
    savewell_core::restore_backup(&save_path, &backups[0].id).unwrap();
    let restored = std::fs::read(&save_path).unwrap();
    assert_eq!(restored, gz);
}
