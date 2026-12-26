import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, CheckCircle2, ShieldCheck, Undo2, X } from "lucide-react";
import { AgentModal } from "./components/AgentModal";
import { AscensionEditor } from "./components/AscensionEditor";
import { BackupPanel } from "./components/BackupPanel";
import { CommandPalette } from "./components/CommandPalette";
import { DiffDrawer } from "./components/DiffDrawer";
import { GenericInspector, type UniversalTab } from "./components/GenericInspector";
import { LibraryView } from "./components/LibraryView";
import { Sidebar } from "./components/Sidebar";
import {
  addGameFolder,
  commitPatches,
  createManualSnapshot,
  createSnapshotForPath,
  deleteSaveFile,
  discoverSaves,
  duplicateSaveFile,
  exportSaveJson,
  importRecipeFile,
  listenForFileDrops,
  openBackupsFolder,
  openSave,
  pickGameFolder,
  pickRecipeFile,
  pickSaveFile,
  previewPatches,
  removeFromSavewell,
  restoreSaveBackup,
  revealInExplorer,
  setWindowTheme,
} from "./lib/tauri";
import type { DiscoveredSave, OpenSaveResponse, PatchOp, PatchPreview } from "./types/save";

type ViewMode = "character" | "overview" | "browse" | "finder" | "history" | "advanced";

export function App() {
  const [theme, setTheme] = useState<"light" | "dark">("light");
  const [saves, setSaves] = useState<DiscoveredSave[]>([]);
  const [loadingList, setLoadingList] = useState(true);
  const [session, setSession] = useState<OpenSaveResponse | null>(null);
  const [opening, setOpening] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [mode, setMode] = useState<ViewMode>("character");
  const [pending, setPending] = useState<Map<string, PatchOp>>(new Map());
  const [reviewPreview, setReviewPreview] = useState<PatchPreview | null>(null);
  const [saving, setSaving] = useState(false);
  const [snapshotting, setSnapshotting] = useState(false);
  const [restoringId, setRestoringId] = useState<string | null>(null);
  const [agentOpen, setAgentOpen] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [inLibrary, setInLibrary] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [dropping, setDropping] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<DiscoveredSave | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [hiddenGames, setHiddenGames] = useState<string[]>(() => {
    try {
      const raw = window.localStorage.getItem("savewell.hidden.games");
      const parsed = raw ? JSON.parse(raw) : [];
      return Array.isArray(parsed) ? parsed : [];
    } catch {
      return [];
    }
  });
  const [hiddenSaves, setHiddenSaves] = useState<string[]>(() => {
    try {
      const raw = window.localStorage.getItem("savewell.hidden.saves");
      const parsed = raw ? JSON.parse(raw) : [];
      return Array.isArray(parsed) ? parsed : [];
    } catch {
      return [];
    }
  });
  const autoOpenedRef = useRef(false);

  const visibleSaves = useMemo(() => {
    const gameSet = new Set(hiddenGames);
    const saveSet = new Set(hiddenSaves);
    return saves.filter((s) => !gameSet.has(s.game_name) && !saveSet.has(s.path));
  }, [saves, hiddenGames, hiddenSaves]);

  const hiddenCount = saves.length - visibleSaves.length;

  const hideGameFromList = (gameName: string) => {
    setHiddenGames((prev) => {
      const next = Array.from(new Set([...prev, gameName]));
      try {
        window.localStorage.setItem("savewell.hidden.games", JSON.stringify(next));
      } catch {}
      return next;
    });
    if (session && activeGameName === gameName) {
      setSession(null);
      setInLibrary(true);
    }
    showToast(`Removed ${gameName} from Savewell list. Your local files were not touched.`);
  };

  const hideSaveFromList = (path: string, label: string) => {
    setHiddenSaves((prev) => {
      const next = Array.from(new Set([...prev, path]));
      try {
        window.localStorage.setItem("savewell.hidden.saves", JSON.stringify(next));
      } catch {}
      return next;
    });
    if (session?.metadata.path === path) {
      setSession(null);
      setInLibrary(true);
    }
    showToast(`Hid ${label} from Savewell list. Your local file was not touched.`);
  };

  const restoreHiddenItems = () => {
    setHiddenGames([]);
    setHiddenSaves([]);
    try {
      window.localStorage.removeItem("savewell.hidden.games");
      window.localStorage.removeItem("savewell.hidden.saves");
    } catch {}
    showToast("Restored all hidden games and saves to Savewell.");
  };

  const handleRemoveGame = async (gameName: string, samplePath: string) => {
    try {
      const updated = await removeFromSavewell(samplePath, gameName);
      setSaves(updated);
      hideGameFromList(gameName);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleRemoveSave = async (path: string, label: string) => {
    try {
      const updated = await removeFromSavewell(path, null);
      setSaves(updated);
      hideSaveFromList(path, label);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleConfirmDeleteSave = async () => {
    if (!deleteTarget) return;
    setDeleting(true);
    setError(null);
    try {
      const target = deleteTarget;
      const res = await deleteSaveFile(target.path);
      setSaves(res.saves);
      if (session?.metadata.path === target.path) {
        setSession(null);
        setInLibrary(true);
      }
      setDeleteTarget(null);
      showToast(`Deleted ${target.file_name} (backup saved: ${res.backup_id}).`);
    } catch (e) {
      setError(String(e));
    } finally {
      setDeleting(false);
    }
  };

  const handleDuplicateSave = async (path: string) => {
    setError(null);
    try {
      const res = await duplicateSaveFile(path);
      setSaves(res.saves);
      await loadPath(res.new_path);
      showToast("Created duplicate save slot and opened it.");
    } catch (e) {
      setError(String(e));
    }
  };

  const handleQuickSnapshot = async (path: string, label: string) => {
    setError(null);
    try {
      await createSnapshotForPath(path, `Quick snapshot of ${label}`);
      if (session?.metadata.path === path) {
        await loadPath(path);
      }
      showToast(`Saved verified safety snapshot for ${label}.`);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleRevealPath = async (path: string) => {
    try {
      await revealInExplorer(path);
    } catch (e) {
      setError(String(e));
    }
  };

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    setWindowTheme(theme);
  }, [theme]);

  const showToast = (msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast(null), 4200);
  };

  const loadPath = useCallback(async (path: string) => {
    setOpening(true);
    setError(null);
    try {
      const res = await openSave(path);
      setSession(res);
      setInLibrary(false);
      setPending(new Map());
      setReviewPreview(null);
      setMode(res.ascension ? "character" : "overview");
    } catch (e) {
      setError(String(e));
    } finally {
      setOpening(false);
    }
  }, []);

  const refreshSaves = useCallback(async () => {
    setLoadingList(true);
    try {
      const list = await discoverSaves();
      setSaves(list);
      if (!autoOpenedRef.current && list.length > 0) {
        autoOpenedRef.current = true;
        await loadPath(list[0].path);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setLoadingList(false);
    }
  }, [loadPath]);

  useEffect(() => {
    refreshSaves();
  }, [refreshSaves]);

  useEffect(() => {
    let cleanup = () => {};
    listenForFileDrops(setDropping, async (paths) => {
      if (paths[0]) {
        await loadPath(paths[0]);
        const list = await discoverSaves();
        setSaves(list);
      }
    }).then((unlisten) => {
      cleanup = unlisten;
    });
    return () => cleanup();
  }, [loadPath]);

  const handleOpenAny = async () => {
    const path = await pickSaveFile();
    if (path) {
      await loadPath(path);
      const list = await discoverSaves();
      setSaves(list);
    }
  };

  const handleAddFolder = async () => {
    const folder = await pickGameFolder();
    if (folder) {
      try {
        const list = await addGameFolder(folder);
        setSaves(list);
        showToast("Added game folder to auto-discovery.");
      } catch (e) {
        setError(String(e));
      }
    }
  };

  const stageOp = (op: PatchOp) => {
    setPending((prev) => {
      const next = new Map(prev);
      next.set(op.pointer, op);
      return next;
    });
  };

  const unstageOp = (pointer: string) => {
    setPending((prev) => {
      const next = new Map(prev);
      next.delete(pointer);
      return next;
    });
  };

  const handleImportRecipe = async () => {
    const path = await pickRecipeFile();
    if (!path) return;
    setError(null);
    try {
      const recipe = await importRecipeFile(path);
      setPending((prev) => {
        const next = new Map(prev);
        for (const op of recipe.ops) {
          next.set(op.pointer, op);
        }
        return next;
      });
      showToast(`Staged recipe "${recipe.name}" (${recipe.ops.length} changes).`);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleManualSnapshot = async (note: string) => {
    setSnapshotting(true);
    setError(null);
    try {
      const refreshed = await createManualSnapshot(note);
      setSession(refreshed);
      showToast("Created verified safety snapshot.");
    } catch (e) {
      setError(String(e));
    } finally {
      setSnapshotting(false);
    }
  };

  const handleOpenBackupsFolder = async () => {
    try {
      await openBackupsFolder();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleExportJson = async () => {
    try {
      const json = await exportSaveJson();
      await navigator.clipboard.writeText(json);
      showToast("Copied readable JSON to clipboard.");
    } catch (e) {
      setError(String(e));
    }
  };

  const openReview = useCallback(async () => {
    if (pending.size === 0) return;
    try {
      const preview = await previewPatches(Array.from(pending.values()));
      setReviewPreview(preview);
    } catch (e) {
      setError(String(e));
    }
  }, [pending]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.tagName === "SELECT";

      if (e.key === "Escape") {
        setReviewPreview(null);
        setAgentOpen(false);
        setPaletteOpen(false);
        setShortcutsOpen(false);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((prev) => !prev);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        if (pending.size > 0) {
          e.preventDefault();
          openReview();
        }
      } else if (!inInput && e.key === "?") {
        e.preventDefault();
        setShortcutsOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pending.size, openReview]);

  const handleCommit = async (note: string, forceIfRunning: boolean) => {
    if (pending.size === 0 || !reviewPreview) return;
    setSaving(true);
    setError(null);
    try {
      const res = await commitPatches(
        Array.from(pending.values()),
        reviewPreview.preview_id,
        forceIfRunning,
        note
      );
      setSession(res.refreshed);
      setPending(new Map());
      setReviewPreview(null);
      showToast(`Saved safely: ${res.commit.plain_summary}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  };

  const handleRestore = async (backupId: string) => {
    setRestoringId(backupId);
    setError(null);
    try {
      const refreshed = await restoreSaveBackup(backupId);
      setSession(refreshed);
      setPending(new Map());
      showToast("Restored your earlier save safely.");
    } catch (e) {
      setError(String(e));
    } finally {
      setRestoringId(null);
    }
  };

  const activeGameName =
    saves.find((s) => s.path === session?.metadata.path)?.game_name ??
    session?.metadata.profile_label ??
    "Savewell";

  const pageTitle =
    session?.ascension?.display_name ??
    session?.smart?.inferred_title ??
    session?.metadata.file_name ??
    "Savewell";

  const statusTone =
    session?.metadata.game_running || session?.metadata.read_only_reason ? "is-warn" : "is-safe";
  const statusText = session?.metadata.game_running
    ? "Game open"
    : session?.metadata.read_only_reason
      ? "Read-only"
      : "Safe to edit";

  return (
    <div className="app-shell">
      {dropping && (
        <div className="drop-overlay" aria-live="polite">
          <div className="drop-card">
            <h2 className="empty-title">Drop save file to open</h2>
            <p className="empty-copy">
              Supports compressed saves, JSON, Paradox saves, Unity saves, TOML, and INI files.
            </p>
          </div>
        </div>
      )}

      {toast && (
        <div className="toast-pill" role="status" aria-live="polite">
          <CheckCircle2 size={15} className="toast-icon" />
          <span>{toast}</span>
        </div>
      )}

      <Sidebar
        saves={visibleSaves}
        hiddenCount={hiddenCount}
        activePath={inLibrary ? null : (session?.metadata.path ?? null)}
        inLibrary={inLibrary || !session}
        loading={loadingList}
        theme={theme}
        onSelect={loadPath}
        onDuplicateSave={handleDuplicateSave}
        onSnapshotSave={handleQuickSnapshot}
        onRevealPath={handleRevealPath}
        onHideGame={hideGameFromList}
        onRemoveGame={handleRemoveGame}
        onHideSave={hideSaveFromList}
        onRemoveSave={handleRemoveSave}
        onRequestDeleteSave={setDeleteTarget}
        onRestoreHidden={restoreHiddenItems}
        onGoLibrary={() => setInLibrary(true)}
        onOpenPalette={() => setPaletteOpen(true)}
        onOpenAny={handleOpenAny}
        onAddFolder={handleAddFolder}
        onRefresh={refreshSaves}
        onToggleTheme={() => setTheme((t) => (t === "light" ? "dark" : "light"))}
        onOpenAgentSheet={() => setAgentOpen(true)}
      />

      <main className="main-pane">
        {session && !inLibrary && (
          <header className="topbar">
            <div className="topbar-title-group">
              <h1 className="topbar-title">{pageTitle}</h1>
              <div className="topbar-meta">
                <span>{activeGameName}</span>
                {session.ascension ? (
                  <span>
                    World of {session.ascension.world_name}, Year {session.ascension.year}
                  </span>
                ) : (
                  <span>{session.metadata.file_name}</span>
                )}
                <span>{session.metadata.technical_format}</span>
              </div>
            </div>

            <div className="topbar-right">
              <span className={`status-pill ${statusTone}`} role="status">
                {statusTone === "is-safe" ? <ShieldCheck size={13} /> : <AlertTriangle size={13} />}
                <span>{statusText}</span>
              </span>

              <div className="segmented" role="tablist" aria-label="Workspace views">
                {session.ascension ? (
                  <>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={mode === "character"}
                      className={`segmented-btn ${mode === "character" ? "is-active" : ""}`}
                      onClick={() => setMode("character")}
                    >
                      Character
                    </button>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={mode === "history"}
                      className={`segmented-btn ${mode === "history" ? "is-active" : ""}`}
                      onClick={() => setMode("history")}
                    >
                      History ({session.backups.length})
                    </button>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={mode === "advanced"}
                      className={`segmented-btn ${mode === "advanced" ? "is-active" : ""}`}
                      onClick={() => setMode("advanced")}
                    >
                      Advanced
                    </button>
                  </>
                ) : (
                  <>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={mode === "overview"}
                      className={`segmented-btn ${mode === "overview" ? "is-active" : ""}`}
                      onClick={() => setMode("overview")}
                    >
                      Overview
                    </button>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={mode === "browse"}
                      className={`segmented-btn ${mode === "browse" ? "is-active" : ""}`}
                      onClick={() => setMode("browse")}
                    >
                      All fields
                    </button>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={mode === "finder"}
                      className={`segmented-btn ${mode === "finder" ? "is-active" : ""}`}
                      onClick={() => setMode("finder")}
                    >
                      Field Finder
                    </button>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={mode === "history"}
                      className={`segmented-btn ${mode === "history" ? "is-active" : ""}`}
                      onClick={() => setMode("history")}
                    >
                      History ({session.backups.length})
                    </button>
                  </>
                )}
              </div>
            </div>
          </header>
        )}

        <div className="canvas">
          {session?.metadata.game_running && (
            <div className="canvas-inner" style={{ marginBottom: 16 }}>
              <div className="notice notice-warning" role="status">
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <AlertTriangle size={16} />
                  <span>
                    {session.metadata.profile_label} appears to be open. Close the game before saving changes.
                  </span>
                </div>
              </div>
            </div>
          )}

          {session?.metadata.read_only_reason && (
            <div className="canvas-inner" style={{ marginBottom: 16 }}>
              <div className="notice notice-warning" role="status">
                <span>{session.metadata.read_only_reason}</span>
              </div>
            </div>
          )}

          {error && (
            <div className="canvas-inner" style={{ marginBottom: 16 }}>
              <div className="notice notice-danger" role="alert">
                <span>{error}</span>
                <button type="button" className="btn btn-sm" onClick={() => setError(null)}>
                  Dismiss
                </button>
              </div>
            </div>
          )}

          {opening ? (
            <div className="empty-state">
              <h2 className="empty-title">Opening save</h2>
              <p className="empty-copy">Reading your save file safely…</p>
            </div>
          ) : !session || inLibrary ? (
            <LibraryView
              saves={visibleSaves}
              hiddenCount={hiddenCount}
              loading={loadingList}
              onOpenSave={loadPath}
              onRevealPath={handleRevealPath}
              onHideGame={hideGameFromList}
              onRemoveGame={handleRemoveGame}
              onRestoreHidden={restoreHiddenItems}
              onOpenFile={handleOpenAny}
              onAddFolder={handleAddFolder}
            />
          ) : mode === "character" && session.ascension ? (
            <AscensionEditor
              view={session.ascension}
              pending={pending}
              onStage={stageOp}
              onUnstage={unstageOp}
              onImportRecipe={handleImportRecipe}
            />
          ) : mode === "history" ? (
            <BackupPanel
              backups={session.backups}
              restoringId={restoringId}
              snapshotting={snapshotting}
              onRestore={handleRestore}
              onSnapshot={handleManualSnapshot}
              onOpenFolder={handleOpenBackupsFolder}
            />
          ) : (
            <GenericInspector
              currentPath={session.metadata.path}
              gameKey={activeGameName}
              technicalFormat={session.metadata.technical_format}
              smart={session.smart}
              rootChildren={session.root_children}
              pending={pending}
              activeTab={
                session.ascension
                  ? undefined
                  : ((mode === "overview" || mode === "browse" || mode === "finder"
                      ? mode
                      : "overview") as UniversalTab)
              }
              showInternalTabs={Boolean(session.ascension)}
              onSelectTab={(nextTab) => {
                if (!session.ascension) setMode(nextTab);
              }}
              onStage={stageOp}
              onUnstage={unstageOp}
              onExportJson={handleExportJson}
              onProfileSaved={(_savedPath, refreshed) => {
                if (refreshed) {
                  setSession(refreshed);
                }
                showToast("Saved reusable game profile. Overview updated.");
              }}
            />
          )}
        </div>

        {pending.size > 0 && (
          <div className="commit-bar" role="region" aria-label="Pending changes">
            <span className="commit-count">
              {pending.size} {pending.size === 1 ? "change ready" : "changes ready"}
            </span>
            <button
              type="button"
              className="btn btn-quiet btn-sm"
              onClick={() => setPending(new Map())}
            >
              <Undo2 size={14} />
              <span>Reset</span>
            </button>
            <button type="button" className="btn btn-primary btn-sm" onClick={openReview}>
              <ShieldCheck size={14} />
              <span>Review and save</span>
            </button>
          </div>
        )}
      </main>

      {reviewPreview && (
        <DiffDrawer
          preview={reviewPreview}
          saving={saving}
          onClose={() => setReviewPreview(null)}
          onCommit={handleCommit}
        />
      )}

      {agentOpen && <AgentModal onClose={() => setAgentOpen(false)} />}

      {deleteTarget && (
        <div
          className="sheet-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label="Delete save file from disk"
        >
          <div className="sheet" style={{ width: "min(460px, 100%)" }}>
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Delete save file from disk?</h2>
                <p className="panel-desc">
                  This removes the actual file from your computer. Savewell automatically keeps a safety backup in your backups folder first.
                </p>
              </div>
              <button
                type="button"
                className="icon-btn"
                onClick={() => !deleting && setDeleteTarget(null)}
                aria-label="Close"
              >
                <X size={16} />
              </button>
            </div>
            <div className="sheet-body">
              <div className="notice notice-danger">
                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  <strong>{deleteTarget.character ?? deleteTarget.file_name}</strong>
                  <span className="mono" style={{ fontSize: 11.5, wordBreak: "break-all" }}>
                    {deleteTarget.path}
                  </span>
                </div>
              </div>
            </div>
            <div className="sheet-foot">
              <button
                type="button"
                className="btn"
                disabled={deleting}
                onClick={() => setDeleteTarget(null)}
              >
                Cancel
              </button>
              <button
                type="button"
                className="btn btn-danger-outline"
                disabled={deleting}
                onClick={handleConfirmDeleteSave}
              >
                {deleting ? "Deleting…" : "Delete from disk"}
              </button>
            </div>
          </div>
        </div>
      )}

      {paletteOpen && (
        <CommandPalette
          saves={saves}
          hasSession={Boolean(session)}
          theme={theme}
          onClose={() => setPaletteOpen(false)}
          onSelectSave={loadPath}
          onGoLibrary={() => setInLibrary(true)}
          onOpenFile={handleOpenAny}
          onAddFolder={handleAddFolder}
          onToggleTheme={() => setTheme((t) => (t === "light" ? "dark" : "light"))}
          onOpenAgent={() => setAgentOpen(true)}
          onSnapshot={() => handleManualSnapshot("Quick snapshot")}
          onExportJson={handleExportJson}
          onOpenFieldFinder={() => {
            setInLibrary(false);
            setMode(session?.ascension ? "advanced" : "finder");
          }}
        />
      )}

      {shortcutsOpen && (
        <div className="sheet-backdrop" role="dialog" aria-modal="true" aria-label="Keyboard shortcuts">
          <div className="sheet" style={{ width: "min(440px, 100%)" }}>
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Keyboard shortcuts</h2>
                <p className="panel-desc">Move quickly without leaving the keyboard.</p>
              </div>
              <button
                type="button"
                className="icon-btn"
                onClick={() => setShortcutsOpen(false)}
                aria-label="Close"
              >
                <X size={16} />
              </button>
            </div>
            <div className="row-list">
              <div className="field-row">
                <span className="field-label">Filter games and saves</span>
                <span className="kbd">Ctrl + K</span>
              </div>
              <div className="field-row">
                <span className="field-label">Review and save staged edits</span>
                <span className="kbd">Ctrl + S</span>
              </div>
              <div className="field-row">
                <span className="field-label">Close review or dialogs</span>
                <span className="kbd">Esc</span>
              </div>
              <div className="field-row">
                <span className="field-label">Show keyboard shortcuts</span>
                <span className="kbd">?</span>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
