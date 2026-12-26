//! Cross-platform save discovery for Windows, macOS, and Linux / Steam Deck.
//! Treats every game as a first-class citizen and sorts games by most recently played.

use crate::error::{Result, SavewellError};
use crate::profile::ProfileId;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredSave {
    pub path: PathBuf,
    pub file_name: String,
    pub game_name: String,
    pub profile: ProfileId,
    pub slot_label: String,
    pub character: Option<String>,
    pub realm: Option<String>,
    pub world_name: Option<String>,
    pub year: Option<i64>,
    pub saved_at: Option<String>,
    pub size_bytes: u64,
}

#[derive(Debug, Deserialize)]
struct AscensionSidecarMeta {
    #[serde(rename = "Character")]
    character: Option<String>,
    #[serde(rename = "Realm")]
    realm: Option<String>,
    #[serde(rename = "WorldName")]
    world_name: Option<String>,
    #[serde(rename = "Year")]
    year: Option<i64>,
    #[serde(rename = "Saved")]
    saved: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct UserFolders {
    folders: Vec<PathBuf>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RecentFiles {
    files: Vec<PathBuf>,
}

const UNIVERSAL_EXTS: &[&str] = &[
    "save",
    "sav",
    "gvas",
    "es3",
    "json",
    "xml",
    "rws",
    "rpgsave",
    "rmmzsave",
    "yaml",
    "yml",
    "toml",
    "ini",
    "cfg",
    "properties",
    "vdf",
    "plist",
    "v2",
    "eu4",
    "ck3",
    "hoi4",
    "v3",
    "db",
    "sqlite",
    "sqlite3",
    "db3",
    "s3db",
    "sl3",
    "nbt",
    "timber",
    "twine",
    "sugarcube",
    "b64",
    "ls",
    "zip",
    "dat",
];

pub fn default_ascension_save_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("SandboxCultivation").join("saves"))
}

fn app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Savewell")
}

pub fn list_custom_folders() -> Vec<PathBuf> {
    let p = app_data_dir().join("folders.json");
    fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice::<UserFolders>(&b).ok())
        .map(|f| f.folders)
        .unwrap_or_default()
}

pub fn add_custom_folder(folder: &Path) -> Result<PathBuf> {
    let canonical = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let dir = app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| SavewellError::Io {
        path: dir.clone(),
        source: e,
    })?;
    let p = dir.join("folders.json");
    let mut folders = list_custom_folders();
    if !folders.iter().any(|f| f == &canonical) {
        folders.push(canonical.clone());
    }
    let data = serde_json::to_vec_pretty(&UserFolders { folders })
        .map_err(|e| SavewellError::Serialize(e.to_string()))?;
    fs::write(&p, data).map_err(|e| SavewellError::Io { path: p, source: e })?;
    Ok(canonical)
}

pub fn record_recent_file(file: &Path) {
    let canonical = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let dir = app_data_dir();
    let _ = fs::create_dir_all(&dir);
    let p = dir.join("recent.json");
    let mut files = fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice::<RecentFiles>(&b).ok())
        .map(|r| r.files)
        .unwrap_or_default();
    files.retain(|f| f != &canonical);
    files.insert(0, canonical);
    files.truncate(12);
    if let Ok(data) = serde_json::to_vec_pretty(&RecentFiles { files }) {
        let _ = fs::write(&p, data);
    }
}

pub fn remove_recent_file(file: &Path) {
    let canonical = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let p = app_data_dir().join("recent.json");
    let mut files = fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice::<RecentFiles>(&b).ok())
        .map(|r| r.files)
        .unwrap_or_default();
    let before = files.len();
    files.retain(|f| f != &canonical && f != file);
    if files.len() != before {
        if let Ok(data) = serde_json::to_vec_pretty(&RecentFiles { files }) {
            let _ = fs::write(&p, data);
        }
    }
}

pub fn remove_custom_folder_matching(path_or_game_name: Option<&Path>, game_name: Option<&str>) {
    let p = app_data_dir().join("folders.json");
    let mut folders = list_custom_folders();
    let before = folders.len();
    let target_canon =
        path_or_game_name.map(|t| fs::canonicalize(t).unwrap_or_else(|_| t.to_path_buf()));
    folders.retain(|f| {
        if let Some(ref tc) = target_canon {
            if f == tc || tc.starts_with(f) {
                return false;
            }
        }
        if let Some(gn) = game_name {
            if f.file_name().and_then(|n| n.to_str()) == Some(gn) {
                return false;
            }
        }
        true
    });
    if folders.len() != before {
        if let Ok(data) = serde_json::to_vec_pretty(&UserFolders { folders }) {
            let _ = fs::write(&p, data);
        }
    }
}

pub fn list_recent_files() -> Vec<PathBuf> {
    let p = app_data_dir().join("recent.json");
    fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice::<RecentFiles>(&b).ok())
        .map(|r| r.files.into_iter().filter(|f| f.is_file()).collect())
        .unwrap_or_default()
}

pub fn discover_known_saves() -> Vec<DiscoveredSave> {
    let mut results = Vec::new();
    let mut seen = HashSet::<PathBuf>::new();

    let mut push_unique = |item: DiscoveredSave| {
        let key = fs::canonicalize(&item.path).unwrap_or_else(|_| item.path.clone());
        if seen.insert(key) {
            results.push(item);
        }
    };

    // 1. Cross-platform Paradox Interactive roots (Windows/macOS Documents, Linux ~/.local/share)
    for pdx_root in paradox_roots() {
        for (game_name, sub, exts) in [
            (
                "Crusader Kings III",
                "Crusader Kings III/save games",
                &["ck3"][..],
            ),
            (
                "Europa Universalis IV",
                "Europa Universalis IV/save games",
                &["eu4"][..],
            ),
            (
                "Hearts of Iron IV",
                "Hearts of Iron IV/save games",
                &["hoi4"][..],
            ),
            ("Stellaris", "Stellaris/save games", &["sav"][..]),
            ("Victoria 3", "Victoria 3/save games", &["v3"][..]),
            ("Victoria II", "Victoria II/save games", &["v2"][..]),
        ] {
            let d = pdx_root.join(sub);
            if d.is_dir() {
                for item in discover_with_exts(&d, game_name, exts, 2, 10) {
                    push_unique(item);
                }
            }
        }
    }

    // 2. Stardew Valley (Windows %AppData%, macOS Application Support, Linux ~/.config)
    for sv_dir in stardew_roots() {
        if let Ok(entries) = fs::read_dir(&sv_dir) {
            for farm in entries.flatten().take(12) {
                let p = farm.path();
                if p.is_dir() {
                    if let Some(folder_name) = p.file_name().and_then(|n| n.to_str()) {
                        let main_save = p.join(folder_name);
                        if main_save.is_file() {
                            if let Some(mut item) =
                                generic_entry_for_file(&main_save, "Stardew Valley")
                            {
                                item.slot_label = "XML".into();
                                push_unique(item);
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. RimWorld (Windows LocalLow, macOS Application Support, Linux ~/.config/unity3d)
    for unity_root in unity_roots() {
        for (game_name, sub, exts) in [
            (
                "RimWorld",
                "Ludeon Studios/RimWorld by Ludeon Studios/Saves",
                &["rws"][..],
            ),
            (
                "Mad Games Tycoon 2",
                "Eggcode/Mad Games Tycoon 2",
                &["sav"][..],
            ),
            (
                "Disco Elysium",
                "ZAUM Studio/Disco Elysium/SaveGames",
                &["zip"][..],
            ),
            (
                "The Life and Suffering of Sir Brante",
                "SEVER/The Life and Suffering of Sir Brante/Saves",
                &["txt"][..],
            ),
            (
                "Cult of the Lamb",
                "Massive Monster/Cult Of The Lamb/saves",
                &["json"][..],
            ),
            (
                "Timberborn",
                "Mechanistry/Timberborn/Saves",
                &["timber"][..],
            ),
        ] {
            let d = unity_root.join(sub);
            if d.is_dir() {
                for item in discover_with_exts(&d, game_name, exts, 4, 10) {
                    push_unique(item);
                }
            }
        }
    }

    // 4. Minecraft (Windows %AppData%\.minecraft, macOS Application Support/minecraft, Linux ~/.minecraft)
    for mc_saves in minecraft_roots() {
        if let Ok(entries) = fs::read_dir(&mc_saves) {
            for world in entries.flatten().take(12) {
                let level_dat = world.path().join("level.dat");
                if level_dat.is_file() {
                    if let Some(mut item) = generic_entry_for_file(&level_dat, "Minecraft") {
                        item.character = world
                            .path()
                            .file_name()
                            .and_then(|n| n.to_str())
                            .map(|s| s.to_string());
                        item.slot_label = "NBT".into();
                        push_unique(item);
                    }
                }
            }
        }
    }

    // 5. Ascension Sandbox (one game profile among many!)
    if let Some(dir) = default_ascension_save_dir() {
        if dir.exists() {
            for item in discover_ascension_dir(&dir) {
                push_unique(item);
            }
        }
    }

    // 6. Godot user:// games (Windows %AppData%\Godot, macOS Application Support/Godot, Linux ~/.local/share/godot)
    for godot_root in godot_roots() {
        if let Ok(entries) = fs::read_dir(&godot_root) {
            for gd in entries.flatten().take(15) {
                let p = gd.path();
                if p.is_dir() {
                    let name = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Godot Game")
                        .to_string();
                    for item in discover_with_exts(&p, &name, &["cfg", "json", "save", "sav"], 2, 8)
                    {
                        push_unique(item);
                    }
                }
            }
        }
    }

    // 7. Ren'Py visual novels (Windows %AppData%\RenPy, macOS ~/Library/RenPy, Linux ~/.renpy)
    for renpy_root in renpy_roots() {
        if let Ok(entries) = fs::read_dir(&renpy_root) {
            for rp in entries.flatten().take(12) {
                let p = rp.path();
                if p.is_dir() {
                    let raw_name = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Ren'Py Game");
                    let clean_name = raw_name
                        .split('-')
                        .next()
                        .unwrap_or(raw_name)
                        .replace('_', " ");
                    for item in discover_with_exts(&p, &clean_name, &["save"], 1, 6) {
                        push_unique(item);
                    }
                }
            }
        }
    }

    // 8. macOS Unity PlayerPrefs (.plist in ~/Library/Preferences)
    #[cfg(target_os = "macos")]
    if let Some(home) = dirs::home_dir() {
        let prefs = home.join("Library").join("Preferences");
        if let Ok(entries) = fs::read_dir(&prefs) {
            for entry in entries.flatten().take(120) {
                let p = entry.path();
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with("unity.") && name.ends_with(".plist") {
                        let game_name = name
                            .trim_start_matches("unity.")
                            .trim_end_matches(".plist")
                            .split('.')
                            .next_back()
                            .unwrap_or("Unity Game")
                            .replace('_', " ");
                        if let Some(item) = generic_entry_for_file(&p, &game_name) {
                            push_unique(item);
                        }
                    }
                }
            }
        }
    }

    // 8b. Unreal Engine Saved/SaveGames & NW.js/Electron HTML5 saves (%LocalAppData%\<Game>)
    if let Some(local) = dirs::data_local_dir() {
        if let Ok(entries) = fs::read_dir(&local) {
            for entry in entries.flatten().take(80) {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let game_name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Local Game")
                    .to_string();
                let sg = p.join("Saved").join("SaveGames");
                if sg.is_dir() {
                    for item in discover_with_exts(&sg, &game_name, &["sav", "gvas"], 2, 8) {
                        push_unique(item);
                    }
                }
                // NW.js / itch.io downloaded HTML5/RPG Maker wrappers store saves under `User Data/Default`
                let nw_def = p.join("User Data").join("Default");
                if nw_def.is_dir() {
                    for item in discover_with_exts(
                        &nw_def,
                        &game_name,
                        &[
                            "rpgsave", "rmmzsave", "save", "sav", "twine", "db", "sqlite",
                        ],
                        2,
                        6,
                    ) {
                        push_unique(item);
                    }
                }
            }
        }
    }

    // 8c. itch.io desktop app library (`%AppData%/itch/apps`, macOS `Application Support/itch/apps`, Linux `~/.config/itch/apps`)
    if let Some(cfg) = dirs::config_dir() {
        let itch_apps = cfg.join("itch").join("apps");
        if itch_apps.is_dir() {
            if let Ok(entries) = fs::read_dir(&itch_apps) {
                for entry in entries.flatten().take(30) {
                    let p = entry.path();
                    if p.is_dir() {
                        let game_name = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("itch.io Game")
                            .replace(['-', '_'], " ");
                        for item in discover_with_exts(
                            &p,
                            &game_name,
                            &[
                                "save",
                                "sav",
                                "rpgsave",
                                "rmmzsave",
                                "twine",
                                "sugarcube",
                                "db",
                                "sqlite",
                            ],
                            3,
                            8,
                        ) {
                            push_unique(item);
                        }
                    }
                }
            }
        }
    }

    // 9. LocalAppData standalone JSON games
    if let Some(local) = dirs::data_local_dir() {
        let night = local.join("Night_secret");
        if night.is_dir() {
            for item in discover_with_exts(&night, "Night Secret", &["json"], 1, 6) {
                push_unique(item);
            }
        }
    }

    // 10. User-added custom game folders
    for folder in list_custom_folders() {
        if folder.exists() {
            let game_name = folder
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Custom Game")
                .to_string();
            for item in discover_generic_dir(&folder, &game_name, 4, 24) {
                push_unique(item);
            }
        }
    }

    // 11. Recently opened files
    for recent in list_recent_files() {
        if let Some(item) = generic_entry_for_file(&recent, "Recent files") {
            push_unique(item);
        }
    }

    // 12. Common cross-platform game roots (Documents/My Games, Saved Games, Proton compatdata)
    for root in common_game_save_roots() {
        if let Ok(entries) = fs::read_dir(&root) {
            for game_dir in entries.flatten().take(15) {
                let path = game_dir.path();
                if !path.is_dir() {
                    continue;
                }
                let game_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Local Game")
                    .to_string();
                for item in discover_generic_dir(&path, &game_name, 2, 6) {
                    push_unique(item);
                }
            }
        }
    }

    // Equal citizenship for ALL games: sort strictly by most recently modified save first!
    results.sort_by(|a, b| {
        b.saved_at
            .as_deref()
            .unwrap_or("")
            .cmp(a.saved_at.as_deref().unwrap_or(""))
            .then_with(|| a.game_name.cmp(&b.game_name))
            .then_with(|| a.file_name.cmp(&b.file_name))
    });
    results
}

fn paradox_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(docs) = dirs::document_dir() {
        let p = docs.join("Paradox Interactive");
        if p.is_dir() {
            out.push(p);
        }
    }
    if let Some(data) = dirs::data_dir() {
        let p = data.join("Paradox Interactive");
        if p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn unity_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(home) = dirs::home_dir() {
        // Windows LocalLow
        let local_low = home.join("AppData").join("LocalLow");
        if local_low.is_dir() {
            out.push(local_low);
        }
        // Linux ~/.config/unity3d
        let linux_unity = home.join(".config").join("unity3d");
        if linux_unity.is_dir() {
            out.push(linux_unity);
        }
        // macOS ~/Library/Application Support
        let mac_app_support = home.join("Library").join("Application Support");
        if mac_app_support.is_dir() {
            out.push(mac_app_support);
        }
    }
    out
}

fn stardew_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        let p = cfg.join("StardewValley").join("Saves");
        if p.is_dir() {
            out.push(p);
        }
    }
    out
}

fn minecraft_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        for name in [".minecraft", "minecraft"] {
            let p = cfg.join(name).join("saves");
            if p.is_dir() {
                out.push(p);
            }
        }
    }
    if let Some(home) = dirs::home_dir() {
        let p = home.join(".minecraft").join("saves");
        if p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn godot_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        let p = cfg.join("Godot").join("app_userdata");
        if p.is_dir() {
            out.push(p);
        }
    }
    if let Some(data) = dirs::data_dir() {
        let p = data.join("godot").join("app_userdata");
        if p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn renpy_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        let p = cfg.join("RenPy");
        if p.is_dir() {
            out.push(p);
        }
    }
    if let Some(home) = dirs::home_dir() {
        for rel in [".renpy", "Library/RenPy"] {
            let p = home.join(rel);
            if p.is_dir() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

fn common_game_save_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(docs) = dirs::document_dir() {
        let mg = docs.join("My Games");
        if mg.is_dir() {
            roots.push(mg);
        }
    }
    if let Some(home) = dirs::home_dir() {
        let sg = home.join("Saved Games");
        if sg.is_dir() {
            roots.push(sg);
        }
        // Linux / Steam Deck Proton prefixes (quick scan of first 12 prefixes)
        #[cfg(target_os = "linux")]
        {
            for steam_base in [
                home.join(".local/share/Steam/steamapps/compatdata"),
                home.join(".steam/steam/steamapps/compatdata"),
            ] {
                if let Ok(entries) = fs::read_dir(&steam_base) {
                    for app in entries.flatten().take(12) {
                        let steamuser = app.path().join("pfx/drive_c/users/steamuser");
                        for sub in ["Documents/My Games", "Saved Games", "AppData/LocalLow"] {
                            let cand = steamuser.join(sub);
                            if cand.is_dir() {
                                roots.push(cand);
                            }
                        }
                    }
                }
            }
        }
    }
    roots
}

fn discover_with_exts(
    dir: &Path,
    game_name: &str,
    exts: &[&str],
    max_depth: usize,
    limit: usize,
) -> Vec<DiscoveredSave> {
    let mut out = Vec::new();
    walk_exts(dir, game_name, exts, 0, max_depth, limit, &mut out);
    out.sort_by(|a, b| {
        b.saved_at
            .as_deref()
            .unwrap_or("")
            .cmp(a.saved_at.as_deref().unwrap_or(""))
    });
    out.truncate(limit);
    out
}

fn walk_exts(
    dir: &Path,
    game_name: &str,
    exts: &[&str],
    depth: usize,
    max_depth: usize,
    limit: usize,
    out: &mut Vec<DiscoveredSave>,
) {
    if depth > max_depth || out.len() >= limit * 3 {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if matches!(name, ".git" | "node_modules" | "target" | "__pycache__") {
                    continue;
                }
            }
            walk_exts(&path, game_name, exts, depth + 1, max_depth, limit, out);
        } else if path.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if exts.contains(&ext.as_str()) && looks_like_supported_save_header(&path) {
                if let Some(item) = generic_entry_for_file(&path, game_name) {
                    out.push(item);
                }
            }
        }
    }
}

pub fn discover_generic_dir(
    dir: &Path,
    game_name: &str,
    max_depth: usize,
    limit: usize,
) -> Vec<DiscoveredSave> {
    discover_with_exts(dir, game_name, UNIVERSAL_EXTS, max_depth, limit)
}

/// Fast 64-byte magic sniff so opaque encrypted binary files (e.g. proprietary `.dat`)
/// don't clutter auto-discovery and produce unsupported errors when clicked.
fn looks_like_supported_save_header(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 64];
    let Ok(n) = f.read(&mut head) else {
        return false;
    };
    if n < 4 {
        return false;
    }
    let slice = &head[..n];

    // Known binary magic headers Savewell decodes natively
    if (slice[0] == 0x1F && slice[1] == 0x8B) // GZIP (JSON/XML/NBT)
        || (slice[0] == 0x28 && slice[1] == 0xB5 && slice[2] == 0x2F && slice[3] == 0xFD) // Zstd
        || &slice[0..4] == b"PK\x03\x04" // ZIP (JSON/Clausewitz)
        || &slice[0..4] == b"GVAS" // Unreal Engine GVAS
        || (n >= 8 && &slice[0..8] == b"bplist00") // Apple binary plist
        || (n >= 16 && &slice[0..16] == b"SQLite format 3\0") // SQLite 3
        || (slice[0] == 0x78 && matches!(slice[1], 0x01 | 0x5E | 0x9C | 0xDA)) // Zlib
        || (slice[0] == 0xFF && slice[1] == 0xFE) // UTF-16LE JSON
        || slice.starts_with(b"SAV01") // Paradox CK3
        || (slice[0] == 0x0A && slice[1] == 0 && slice[2] <= 32)
    // Raw NBT compound
    {
        return true;
    }

    // Otherwise require plausible UTF-8 / Latin-1 text (no NUL bytes, mostly printable)
    if slice.contains(&0) {
        return false;
    }
    let printable = slice
        .iter()
        .filter(|&&b| matches!(b, 0x09 | 0x0A | 0x0D | 0x20..=0x7E) || b >= 0xC0)
        .count();
    printable * 10 >= n * 8
}

fn generic_entry_for_file(path: &Path, game_name: &str) -> Option<DiscoveredSave> {
    let meta = fs::metadata(path).ok()?;
    let size_bytes = meta.len();
    if size_bytes < 16 {
        return None;
    }
    let file_name = path.file_name()?.to_str()?.to_string();
    let saved_at = meta
        .modified()
        .ok()
        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_uppercase())
        .unwrap_or_else(|| "Save".into());
    let clean_stem = file_name
        .trim_end_matches(".ntwtf.zip")
        .trim_end_matches(".rpgsave")
        .trim_end_matches(".rmmzsave")
        .trim_end_matches(".save")
        .trim_end_matches(".sav")
        .trim_end_matches(".json")
        .trim_end_matches(".xml")
        .trim_end_matches(".rws")
        .trim_end_matches(".txt")
        .trim_end_matches(".cfg")
        .trim_end_matches(".ck3")
        .trim_end_matches(".eu4")
        .trim_end_matches(".hoi4")
        .trim_end_matches(".v2")
        .trim_end_matches(".v3")
        .trim_end_matches(".plist")
        .trim_end_matches(".sqlite3")
        .trim_end_matches(".sqlite")
        .trim_end_matches(".s3db")
        .trim_end_matches(".db3")
        .trim_end_matches(".sl3")
        .trim_end_matches(".db")
        .trim_end_matches(".gvas")
        .replace('_', " ");

    Some(DiscoveredSave {
        path: path.to_path_buf(),
        file_name,
        game_name: game_name.to_string(),
        profile: ProfileId::Generic,
        slot_label: ext,
        character: Some(clean_stem),
        realm: None,
        world_name: None,
        year: None,
        saved_at,
        size_bytes,
    })
}

pub fn discover_ascension_dir(dir: &Path) -> Vec<DiscoveredSave> {
    let mut out = Vec::new();
    let Ok(read_dir) = fs::read_dir(dir) else {
        return out;
    };

    for entry in read_dir.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
        else {
            continue;
        };

        let (slot_label, meta_path) = if let Some(stem) = name.strip_suffix(".save") {
            ("Latest".to_string(), dir.join(format!("{stem}.meta.json")))
        } else if let Some(stem) = name.strip_suffix(".sav") {
            let label = stem
                .rsplit_once('.')
                .map(|(_, s)| format!("Slot {}", s.trim_start_matches("slot")))
                .unwrap_or_else(|| "Slot".to_string());
            (label, dir.join(format!("{stem}.json")))
        } else {
            continue;
        };

        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let meta: Option<AscensionSidecarMeta> = fs::read(&meta_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());

        let saved_at = meta.as_ref().and_then(|m| m.saved.clone()).or_else(|| {
            entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
        });

        out.push(DiscoveredSave {
            path,
            file_name: name,
            game_name: "Ascension Sandbox".into(),
            profile: ProfileId::AscensionSandbox,
            slot_label,
            character: meta.as_ref().and_then(|m| m.character.clone()),
            realm: meta.as_ref().and_then(|m| m.realm.clone()),
            world_name: meta.as_ref().and_then(|m| m.world_name.clone()),
            year: meta.as_ref().and_then(|m| m.year),
            saved_at,
            size_bytes,
        });
    }

    out
}
