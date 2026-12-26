import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AgentConnectionInfo,
  BackupEntry,
  CommitResponse,
  CompareChange,
  DeleteSaveResponse,
  DiscoveredSave,
  DuplicateSaveResponse,
  DynamicProfileInput,
  EditorConnectEntry,
  ImportedRecipe,
  McpHealthStatus,
  OpenSaveResponse,
  PatchOp,
  PatchPreview,
  SaveProfileResponse,
  SearchHit,
  TreeNodeSummary,
} from "../types/save";

export async function discoverSaves(): Promise<DiscoveredSave[]> {
  return invoke<DiscoveredSave[]>("discover_saves");
}

export async function pickSaveFile(title = "Choose a game save file"): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title,
    filters: [
      { name: "All Files", extensions: ["*"] },
      {
        name: "SQLite Databases",
        extensions: ["db", "sqlite", "sqlite3", "db3", "s3db", "sl3"],
      },
      {
        name: "Common Save & Config Files",
        extensions: [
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
          "zip",
          "v2",
          "eu4",
          "ck3",
          "hoi4",
          "v3",
          "toml",
          "ini",
          "cfg",
          "properties",
          "vdf",
          "acf",
          "plist",
          "nbt",
          "timber",
          "txt",
          "dat",
          "gz",
        ],
      },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickRecipeFile(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Choose a Savewell recipe (.toml)",
    filters: [{ name: "Savewell Recipe", extensions: ["toml"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickGameFolder(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: true,
    title: "Add a game save folder",
  });
  return typeof selected === "string" ? selected : null;
}

export async function addGameFolder(folder: string): Promise<DiscoveredSave[]> {
  return invoke<DiscoveredSave[]>("add_game_folder", { folder });
}

export async function setWindowTheme(theme: "light" | "dark"): Promise<void> {
  try {
    await invoke("set_window_theme", { theme });
  } catch {
    // Ignore outside Tauri runtime
  }
}

export async function listenForFileDrops(
  onHover: (hovering: boolean) => void,
  onDrop: (paths: string[]) => void
): Promise<() => void> {
  try {
    const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "over" || event.payload.type === "enter") {
        onHover(true);
      } else if (event.payload.type === "leave") {
        onHover(false);
      } else if (event.payload.type === "drop") {
        onHover(false);
        if (event.payload.paths.length > 0) {
          onDrop(event.payload.paths);
        }
      }
    });
    return unlisten;
  } catch {
    return () => {};
  }
}

export async function openSave(path: string): Promise<OpenSaveResponse> {
  return invoke<OpenSaveResponse>("open_save", { path });
}

export async function listChildren(
  pointer: string,
  offset = 0,
  limit = 200
): Promise<TreeNodeSummary[]> {
  return invoke<TreeNodeSummary[]>("list_children", { pointer, offset, limit });
}

export async function searchSave(query: string, limit = 40): Promise<SearchHit[]> {
  return invoke<SearchHit[]>("search_save", { query, limit });
}

export async function compareTwoSaves(
  beforePath: string,
  afterPath: string,
  limit = 60
): Promise<CompareChange[]> {
  return invoke<CompareChange[]>("compare_two_saves", {
    beforePath,
    afterPath,
    limit,
  });
}

export async function previewPatches(ops: PatchOp[]): Promise<PatchPreview> {
  return invoke<PatchPreview>("preview_patches", { ops });
}

export async function commitPatches(
  ops: PatchOp[],
  previewId: string,
  forceIfRunning = false,
  note?: string
): Promise<CommitResponse> {
  return invoke<CommitResponse>("commit_patches", {
    ops,
    previewId,
    forceIfRunning,
    note: note?.trim() ? note.trim() : null,
  });
}

export async function createManualSnapshot(note?: string): Promise<OpenSaveResponse> {
  return invoke<OpenSaveResponse>("create_manual_snapshot", {
    note: note?.trim() ? note.trim() : null,
  });
}

export async function openBackupsFolder(): Promise<string> {
  return invoke<string>("open_backups_folder");
}

export async function importRecipeFile(path: string): Promise<ImportedRecipe> {
  return invoke<ImportedRecipe>("import_recipe_file", { path });
}

export async function exportSaveJson(): Promise<string> {
  return invoke<string>("export_save_json");
}

export async function restoreSaveBackup(backupId: string): Promise<OpenSaveResponse> {
  return invoke<OpenSaveResponse>("restore_save_backup", { backupId });
}

export async function getAgentInfo(): Promise<AgentConnectionInfo> {
  return invoke<AgentConnectionInfo>("get_agent_info");
}

export async function checkMcpHealth(): Promise<McpHealthStatus> {
  return invoke<McpHealthStatus>("check_mcp_health");
}

export async function saveGameProfile(profile: DynamicProfileInput): Promise<SaveProfileResponse> {
  return invoke<SaveProfileResponse>("save_game_profile", { profile });
}

export async function autoConnectAiEditors(compact = false): Promise<EditorConnectEntry[]> {
  return invoke<EditorConnectEntry[]>("auto_connect_ai_editors", { compact });
}

export async function removeFromSavewell(
  path?: string | null,
  gameName?: string | null
): Promise<DiscoveredSave[]> {
  return invoke<DiscoveredSave[]>("remove_from_savewell", {
    path: path ?? null,
    gameName: gameName ?? null,
  });
}

export async function deleteSaveFile(path: string): Promise<DeleteSaveResponse> {
  return invoke<DeleteSaveResponse>("delete_save_file", { path });
}

export async function duplicateSaveFile(path: string): Promise<DuplicateSaveResponse> {
  return invoke<DuplicateSaveResponse>("duplicate_save_file", { path });
}

export async function createSnapshotForPath(path: string, note?: string): Promise<BackupEntry> {
  return invoke<BackupEntry>("create_snapshot_for_path", {
    path,
    note: note?.trim() ? note.trim() : null,
  });
}

export async function revealInExplorer(path: string): Promise<void> {
  return invoke<void>("reveal_in_explorer", { path });
}
