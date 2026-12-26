use savewell_core::{
    add_custom_folder, analyze_generic_save, backup_dir_for, backup_root_dir, compare_values,
    create_backup, discover_known_saves, extract_ascension_view, list_backups, record_recent_file,
    remove_custom_folder_matching, remove_recent_file, restore_backup, save_dynamic_profile,
    AscensionView, BackupEntry, CommitOptions, CommitResult, CompareChange, DiscoveredSave,
    DynamicProfile, PatchOp, PatchPreview, ProfileId, Recipe, SaveDocument, SaveMetadata,
    SearchHit, SmartSummary, TreeNodeSummary,
};
use serde::Serialize;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use tauri::{State, Theme, Window};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct AppState {
    session: Mutex<Option<SaveDocument>>,
}

#[derive(Debug, Serialize)]
pub struct OpenSaveResponse {
    pub metadata: SaveMetadata,
    pub ascension: Option<AscensionView>,
    pub smart: Option<SmartSummary>,
    pub root_children: Vec<TreeNodeSummary>,
    pub backups: Vec<BackupEntry>,
    pub open_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct CommitResponse {
    pub commit: CommitResult,
    pub refreshed: OpenSaveResponse,
}

#[derive(Debug, Serialize)]
pub struct AgentConnectionInfo {
    pub cli_command: String,
    pub cli_path: String,
    pub mcp_json: String,
    pub sample_cli: String,
}

#[derive(Debug, Serialize)]
pub struct McpHealthStatus {
    pub ok: bool,
    pub binary_path: String,
    pub tool_count: usize,
    pub tools: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ImportedRecipe {
    pub name: String,
    pub game: String,
    pub description: String,
    pub ops: Vec<PatchOp>,
}

fn build_open_response(doc: &SaveDocument, open_ms: u64) -> Result<OpenSaveResponse, String> {
    let metadata = doc.metadata();
    let ascension = if doc.profile == ProfileId::AscensionSandbox {
        Some(extract_ascension_view(doc).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let smart = if ascension.is_none() {
        Some(analyze_generic_save(doc))
    } else {
        None
    };
    // Keep huge Ascension saves ultra-fast: only parse full generic tree eagerly for non-Ascension saves!
    let root_children = if ascension.is_some() {
        Vec::new()
    } else {
        doc.list_children("", 0, 500).map_err(|e| e.to_string())?
    };
    let backups = list_backups(&doc.path).unwrap_or_default();

    Ok(OpenSaveResponse {
        metadata,
        ascension,
        smart,
        root_children,
        backups,
        open_ms,
    })
}

fn resolve_sibling_cli_binary() -> Option<PathBuf> {
    let candidates = if cfg!(windows) {
        ["savewell-cli.exe", "savewell.exe"]
    } else {
        ["savewell-cli", "savewell"]
    };

    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    for name in candidates {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn resolve_cli_binary_display() -> String {
    resolve_sibling_cli_binary()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "savewell-cli".to_string())
}

#[tauri::command]
fn discover_saves() -> Vec<DiscoveredSave> {
    discover_known_saves()
}

#[tauri::command]
fn add_game_folder(folder: String) -> Result<Vec<DiscoveredSave>, String> {
    add_custom_folder(&PathBuf::from(folder)).map_err(|e| e.to_string())?;
    Ok(discover_known_saves())
}

#[tauri::command]
fn set_window_theme(theme: String, window: Window) -> Result<(), String> {
    let native = match theme.as_str() {
        "dark" => Some(Theme::Dark),
        _ => Some(Theme::Light),
    };
    window.set_theme(native).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_save(path: String, state: State<AppState>) -> Result<OpenSaveResponse, String> {
    let started = std::time::Instant::now();
    let pb = PathBuf::from(&path);
    let doc = SaveDocument::open(&pb).map_err(|e| e.to_string())?;
    record_recent_file(&pb);
    let response = build_open_response(&doc, started.elapsed().as_millis() as u64)?;
    let mut guard = state.session.lock().map_err(|e| e.to_string())?;
    *guard = Some(doc);
    Ok(response)
}

#[tauri::command]
fn list_children(
    pointer: String,
    offset: usize,
    limit: usize,
    state: State<AppState>,
) -> Result<Vec<TreeNodeSummary>, String> {
    let guard = state.session.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_ref().ok_or("No save file is currently open")?;
    doc.list_children(&pointer, offset, limit)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn search_save(
    query: String,
    limit: usize,
    state: State<AppState>,
) -> Result<Vec<SearchHit>, String> {
    let guard = state.session.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_ref().ok_or("No save file is currently open")?;
    doc.search(&query, limit).map_err(|e| e.to_string())
}

#[tauri::command]
fn compare_two_saves(
    before_path: String,
    after_path: String,
    limit: usize,
) -> Result<Vec<CompareChange>, String> {
    let doc_a = SaveDocument::open(&PathBuf::from(before_path)).map_err(|e| e.to_string())?;
    let doc_b = SaveDocument::open(&PathBuf::from(after_path)).map_err(|e| e.to_string())?;
    let root_a = doc_a.root().map_err(|e| e.to_string())?;
    let root_b = doc_b.root().map_err(|e| e.to_string())?;
    Ok(compare_values(root_a, root_b, limit))
}

#[tauri::command]
fn preview_patches(ops: Vec<PatchOp>, state: State<AppState>) -> Result<PatchPreview, String> {
    let guard = state.session.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_ref().ok_or("No save file is currently open")?;
    doc.preview(&ops).map_err(|e| e.to_string())
}

#[tauri::command]
fn commit_patches(
    ops: Vec<PatchOp>,
    preview_id: String,
    force_if_running: bool,
    note: Option<String>,
    state: State<AppState>,
) -> Result<CommitResponse, String> {
    let started = std::time::Instant::now();
    let mut guard = state.session.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_mut().ok_or("No save file is currently open")?;
    let commit = doc
        .commit(
            &ops,
            CommitOptions {
                preview_id: Some(preview_id),
                force_if_running,
                allow_unknown_version: false,
                note,
            },
        )
        .map_err(|e| e.to_string())?;
    let refreshed = build_open_response(doc, started.elapsed().as_millis() as u64)?;
    Ok(CommitResponse { commit, refreshed })
}

#[tauri::command]
fn create_manual_snapshot(
    note: Option<String>,
    state: State<AppState>,
) -> Result<OpenSaveResponse, String> {
    let started = std::time::Instant::now();
    let guard = state.session.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_ref().ok_or("No save file is currently open")?;
    let label = note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Manual safety snapshot");
    create_backup(&doc.path, label, note.as_deref()).map_err(|e| e.to_string())?;
    build_open_response(doc, started.elapsed().as_millis() as u64)
}

#[tauri::command]
fn open_backups_folder(state: State<AppState>) -> Result<String, String> {
    let guard = state.session.lock().map_err(|e| e.to_string())?;
    let dir = if let Some(doc) = guard.as_ref() {
        backup_dir_for(&doc.path).map_err(|e| e.to_string())?
    } else {
        backup_root_dir()
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    Ok(dir.display().to_string())
}

#[tauri::command]
fn import_recipe_file(path: String, state: State<AppState>) -> Result<ImportedRecipe, String> {
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > 1024 * 1024 {
        return Err("Recipe file is too large (limit is 1 MB)".into());
    }
    let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let recipe = Recipe::parse_toml(&content).map_err(|e| e.to_string())?;
    let guard = state.session.lock().map_err(|e| e.to_string())?;
    let player_id = guard.as_ref().and_then(|doc| {
        if doc.profile == ProfileId::AscensionSandbox {
            doc.get_value("/PlayerId")
                .ok()
                .flatten()
                .and_then(|v| v.as_i64())
                .map(|id| id.to_string())
        } else {
            None
        }
    });
    let ops = recipe
        .to_patch_ops(player_id.as_deref())
        .map_err(|e| e.to_string())?;
    Ok(ImportedRecipe {
        name: recipe.name,
        game: recipe.game,
        description: recipe.description,
        ops,
    })
}

#[tauri::command]
fn export_save_json(state: State<AppState>) -> Result<String, String> {
    let guard = state.session.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_ref().ok_or("No save file is currently open")?;
    doc.export_pretty_json().map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_save_backup(
    backup_id: String,
    state: State<AppState>,
) -> Result<OpenSaveResponse, String> {
    let started = std::time::Instant::now();
    let mut guard = state.session.lock().map_err(|e| e.to_string())?;
    let path = guard
        .as_ref()
        .ok_or("No save file is currently open")?
        .path
        .clone();
    restore_backup(&path, &backup_id).map_err(|e| e.to_string())?;
    let reloaded = SaveDocument::open(&path).map_err(|e| e.to_string())?;
    let response = build_open_response(&reloaded, started.elapsed().as_millis() as u64)?;
    *guard = Some(reloaded);
    Ok(response)
}

#[tauri::command]
fn get_agent_info() -> AgentConnectionInfo {
    let cli_path = resolve_cli_binary_display();

    let mcp_json = serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "savewell": {
                "command": cli_path,
                "args": ["mcp"]
            }
        }
    }))
    .unwrap_or_default();

    AgentConnectionInfo {
        cli_command: format!("{cli_path} mcp"),
        cli_path: cli_path.clone(),
        mcp_json,
        sample_cli: format!("{cli_path} discover --json"),
    }
}

#[tauri::command]
fn check_mcp_health() -> McpHealthStatus {
    let Some(binary_pb) = resolve_sibling_cli_binary() else {
        return McpHealthStatus {
            ok: false,
            binary_path: "savewell-cli".into(),
            tool_count: 0,
            tools: Vec::new(),
            error: Some(
                "Companion CLI binary not found next to Savewell (skipped PATH lookup for security)"
                    .into(),
            ),
        };
    };
    let binary_path = binary_pb.display().to_string();
    let mut cmd = Command::new(&binary_pb);
    cmd.arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return McpHealthStatus {
                ok: false,
                binary_path,
                tool_count: 0,
                tools: Vec::new(),
                error: Some(format!("Could not start MCP server: {e}")),
            };
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        );
        let _ = writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{{}}}}"#
        );
    }

    let mut tools = Vec::new();
    let mut init_ok = false;

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&line) {
                if val.get("id").and_then(|v| v.as_i64()) == Some(1) && val.get("result").is_some()
                {
                    init_ok = true;
                } else if val.get("id").and_then(|v| v.as_i64()) == Some(2) {
                    if let Some(arr) = val.pointer("/result/tools").and_then(|v| v.as_array()) {
                        for t in arr {
                            if let Some(name) = t.get("name").and_then(|n| n.as_str()) {
                                tools.push(name.to_string());
                            }
                        }
                    }
                    break;
                }
            }
        }
    }

    let _ = child.wait();
    let ok = init_ok && !tools.is_empty();
    McpHealthStatus {
        ok,
        binary_path,
        tool_count: tools.len(),
        tools,
        error: if ok {
            None
        } else {
            Some("MCP server did not respond with tools list".into())
        },
    }
}

#[derive(Debug, Serialize)]
pub struct SaveProfileResponse {
    pub saved_path: String,
    pub refreshed: Option<OpenSaveResponse>,
}

#[derive(Debug, Serialize, serde::Deserialize)]
pub struct EditorConnectEntry {
    pub client: String,
    pub config_path: String,
    pub status: String,
    pub dry_run: bool,
}

#[tauri::command]
fn save_game_profile(
    profile: DynamicProfile,
    state: State<'_, AppState>,
) -> Result<SaveProfileResponse, String> {
    let saved = save_dynamic_profile(&profile).map_err(|e| e.to_string())?;
    let guard = state.session.lock().map_err(|_| "State lock poisoned")?;
    let refreshed = if let Some(doc) = guard.as_ref() {
        Some(build_open_response(doc, 0)?)
    } else {
        None
    };
    Ok(SaveProfileResponse {
        saved_path: saved.display().to_string(),
        refreshed,
    })
}

#[tauri::command]
fn auto_connect_ai_editors(compact: bool) -> Result<Vec<EditorConnectEntry>, String> {
    let Some(cli_bin) = resolve_sibling_cli_binary() else {
        return Err("Companion CLI (savewell-cli) not found alongside Savewell.".into());
    };
    let mut cmd = Command::new(&cli_bin);
    cmd.arg("--json").arg("connect").arg("--auto");
    if compact {
        cmd.arg("--profile").arg("compact");
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let output = cmd
        .output()
        .map_err(|e| format!("Could not run savewell-cli connect: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Auto-connect failed: {}", stderr.trim()));
    }
    let entries: Vec<EditorConnectEntry> = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Unexpected connect output: {e}"))?;
    Ok(entries)
}

#[derive(Debug, Serialize)]
pub struct DeleteSaveResponse {
    pub backup_id: String,
    pub deleted_path: String,
    pub saves: Vec<DiscoveredSave>,
}

#[derive(Debug, Serialize)]
pub struct DuplicateSaveResponse {
    pub new_path: String,
    pub saves: Vec<DiscoveredSave>,
}

#[tauri::command]
fn remove_from_savewell(
    path: Option<String>,
    game_name: Option<String>,
) -> Result<Vec<DiscoveredSave>, String> {
    if let Some(ref p) = path {
        remove_recent_file(&PathBuf::from(p));
    }
    let path_ref = path.as_ref().map(PathBuf::from);
    remove_custom_folder_matching(path_ref.as_deref(), game_name.as_deref());
    Ok(discover_known_saves())
}

#[tauri::command]
fn delete_save_file(
    path: String,
    state: State<'_, AppState>,
) -> Result<DeleteSaveResponse, String> {
    let pb = PathBuf::from(&path);
    if !pb.is_file() {
        return Err("Target save file does not exist or is not a regular file.".into());
    }
    // Always create a verified external backup BEFORE deleting from disk!
    let backup = create_backup(
        &pb,
        "Auto-backup before deleting save",
        Some("Deleted from disk via Savewell"),
    )
    .map_err(|e| format!("Refused to delete because safety backup failed: {e}"))?;

    std::fs::remove_file(&pb).map_err(|e| format!("Could not delete save file: {e}"))?;
    remove_recent_file(&pb);

    if let Ok(mut guard) = state.session.lock() {
        if guard.as_ref().is_some_and(|doc| doc.path == pb) {
            *guard = None;
        }
    }

    Ok(DeleteSaveResponse {
        backup_id: backup.id,
        deleted_path: pb.display().to_string(),
        saves: discover_known_saves(),
    })
}

#[tauri::command]
fn duplicate_save_file(path: String) -> Result<DuplicateSaveResponse, String> {
    let pb = PathBuf::from(&path);
    if !pb.is_file() {
        return Err("Source save file does not exist.".into());
    }
    let parent = pb
        .parent()
        .ok_or("Could not resolve save parent directory")?;
    let stem = pb.file_stem().and_then(|s| s.to_str()).unwrap_or("save");
    let ext = pb.extension().and_then(|e| e.to_str());

    let mut candidate = match ext {
        Some(e) => parent.join(format!("{stem}_copy.{e}")),
        None => parent.join(format!("{stem}_copy")),
    };
    let mut n = 2usize;
    while candidate.exists() {
        candidate = match ext {
            Some(e) => parent.join(format!("{stem}_copy_{n}.{e}")),
            None => parent.join(format!("{stem}_copy_{n}")),
        };
        n += 1;
    }

    std::fs::copy(&pb, &candidate).map_err(|e| format!("Could not duplicate save file: {e}"))?;
    record_recent_file(&candidate);

    Ok(DuplicateSaveResponse {
        new_path: candidate.display().to_string(),
        saves: discover_known_saves(),
    })
}

#[tauri::command]
fn create_snapshot_for_path(path: String, note: Option<String>) -> Result<BackupEntry, String> {
    let pb = PathBuf::from(&path);
    if !pb.is_file() {
        return Err("Save file does not exist.".into());
    }
    let label = note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Quick safety snapshot");
    create_backup(&pb, label, note.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn reveal_in_explorer(path: String) -> Result<(), String> {
    let pb = PathBuf::from(&path);
    if !pb.exists() {
        return Err("File no longer exists on disk.".into());
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(format!("/select,{}", pb.display()))
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(&pb)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        let dir = pb.parent().unwrap_or(&pb);
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            session: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            discover_saves,
            add_game_folder,
            set_window_theme,
            open_save,
            list_children,
            search_save,
            compare_two_saves,
            preview_patches,
            commit_patches,
            create_manual_snapshot,
            open_backups_folder,
            import_recipe_file,
            export_save_json,
            restore_save_backup,
            get_agent_info,
            check_mcp_health,
            save_game_profile,
            auto_connect_ai_editors,
            remove_from_savewell,
            delete_save_file,
            duplicate_save_file,
            create_snapshot_for_path,
            reveal_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Savewell");
}
