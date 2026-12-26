import { useEffect, useMemo, useRef, useState } from "react";
import {
  ChevronRight,
  Eye,
  EyeOff,
  FolderOpen,
  FolderPlus,
  LayoutGrid,
  Moon,
  RefreshCw,
  Search,
  Sun,
  Terminal,
  X,
} from "lucide-react";
import type { DiscoveredSave } from "../types/save";

interface SidebarProps {
  saves: DiscoveredSave[];
  hiddenCount: number;
  activePath: string | null;
  inLibrary: boolean;
  loading: boolean;
  theme: "light" | "dark";
  onSelect: (path: string) => void;
  onHideGame: (gameName: string) => void;
  onHideSave: (path: string, label: string) => void;
  onRestoreHidden: () => void;
  onGoLibrary: () => void;
  onOpenPalette: () => void;
  onOpenAny: () => void;
  onAddFolder: () => void;
  onRefresh: () => void;
  onToggleTheme: () => void;
  onOpenAgentSheet: () => void;
}

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function formatWhen(iso: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const now = new Date();
  const sameDay =
    d.getFullYear() === now.getFullYear() &&
    d.getMonth() === now.getMonth() &&
    d.getDate() === now.getDate();
  if (sameDay) {
    return d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  }
  return d.toLocaleDateString([], { month: "short", day: "numeric" });
}

function SavewellMark() {
  return (
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        d="M5 4.5C5 3.67 5.67 3 6.5 3H17.5C18.33 3 19 3.67 19 4.5V20.5L12 16.2L5 20.5V4.5Z"
        stroke="currentColor"
        strokeWidth="2.1"
        strokeLinejoin="round"
      />
      <path d="M9 9.5H15" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" />
    </svg>
  );
}

export function Sidebar({
  saves,
  hiddenCount,
  activePath,
  inLibrary,
  loading,
  theme,
  onSelect,
  onHideGame,
  onHideSave,
  onRestoreHidden,
  onGoLibrary,
  onOpenPalette,
  onOpenAny,
  onAddFolder,
  onRefresh,
  onToggleTheme,
  onOpenAgentSheet,
}: SidebarProps) {
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const initializedGroups = useRef(false);

  const grouped = useMemo(() => {
    const map = new Map<string, DiscoveredSave[]>();
    for (const s of saves) {
      const list = map.get(s.game_name) ?? [];
      list.push(s);
      map.set(s.game_name, list);
    }
    return Array.from(map.entries());
  }, [saves]);

  // Keep the first 2 games expanded by default, gently collapse the rest when 4+ games exist
  useEffect(() => {
    if (!initializedGroups.current && grouped.length > 3) {
      initializedGroups.current = true;
      setCollapsed(new Set(grouped.slice(2).map(([name]) => name)));
    }
  }, [grouped]);

  const toggleGroup = (name: string) => {
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });
  };

  return (
    <aside className="sidebar" aria-label="Game saves">
      <div className="sidebar-header">
        <button
          type="button"
          className="brand-mark brand-btn"
          onClick={onGoLibrary}
          title="Open Game Library"
        >
          <span className="brand-glyph" aria-hidden="true">
            <SavewellMark />
          </span>
          <span>Savewell</span>
        </button>
        <div style={{ display: "flex", gap: 4 }}>
          <button
            type="button"
            className="icon-btn"
            onClick={onRefresh}
            title="Refresh saves"
            aria-label="Refresh saves"
          >
            <RefreshCw size={15} />
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={onToggleTheme}
            title={theme === "light" ? "Dark appearance" : "Light appearance"}
            aria-label="Toggle appearance"
          >
            {theme === "light" ? <Moon size={15} /> : <Sun size={15} />}
          </button>
        </div>
      </div>

      <div className="sidebar-search">
        <button
          type="button"
          className="search-trigger"
          onClick={onOpenPalette}
          aria-label="Open command palette"
        >
          <span className="search-trigger-left">
            <Search size={14} />
            <span>Quick search…</span>
          </span>
          <span className="kbd">Ctrl+K</span>
        </button>
      </div>

      <div className="sidebar-nav-row">
        <button
          type="button"
          className={`nav-pill-btn ${inLibrary ? "is-active" : ""}`}
          onClick={onGoLibrary}
        >
          <LayoutGrid size={14} />
          <span>All games</span>
          <span className="game-count" style={{ marginLeft: "auto" }}>
            {grouped.length}
          </span>
        </button>
      </div>

      <div className="sidebar-actions">
        <button type="button" className="btn btn-sm" onClick={onOpenAny}>
          <FolderOpen size={14} />
          <span>Open file</span>
        </button>
        <button type="button" className="btn btn-sm" onClick={onAddFolder}>
          <FolderPlus size={14} />
          <span>Add folder</span>
        </button>
      </div>

      <div className="sidebar-list">
        {loading && saves.length === 0 ? (
          <div style={{ padding: "12px 8px", fontSize: 12.5, color: "var(--color-ink-muted)" }}>
            Scanning your games…
          </div>
        ) : grouped.length === 0 ? (
          <div style={{ padding: "12px 8px", fontSize: 12.5, color: "var(--color-ink-muted)" }}>
            Drop any save file here, or click Open file above.
          </div>
        ) : (
          grouped.map(([gameName, list]) => {
            const isOpen = !collapsed.has(gameName);
            return (
              <div key={gameName}>
                <div className="game-group-row">
                  <button
                    type="button"
                    className="game-group-btn"
                    aria-expanded={isOpen}
                    onClick={() => toggleGroup(gameName)}
                  >
                    <span className="game-group-left">
                      <ChevronRight
                        size={13}
                        className={`game-chevron ${isOpen ? "is-open" : ""}`}
                      />
                      <span className="game-group-name">{gameName}</span>
                    </span>
                    <span className="game-count">{list.length}</span>
                  </button>
                  <button
                    type="button"
                    className="list-hide-btn"
                    title={`Remove ${gameName} from list (keeps local files)`}
                    aria-label={`Remove ${gameName} from Savewell list`}
                    onClick={() => onHideGame(gameName)}
                  >
                    <EyeOff size={12} />
                  </button>
                </div>

                {isOpen &&
                  list.map((s) => {
                    const isActive = activePath === s.path;
                    const isLatest = s.slot_label === "Latest";
                    const displayLabel = s.character ?? s.file_name;
                    return (
                      <div key={s.path} className="save-item-wrap">
                        <button
                          type="button"
                          className={`save-item ${isActive ? "is-active" : ""}`}
                          onClick={() => onSelect(s.path)}
                        >
                          <div className="save-item-top">
                            <span className="save-item-name">{displayLabel}</span>
                            <span className={`slot-badge ${isLatest ? "is-latest" : ""}`}>
                              {s.slot_label}
                            </span>
                          </div>
                          <div className="save-item-sub">
                            <span>{s.realm ?? s.world_name ?? formatSize(s.size_bytes)}</span>
                            <span className="tabular">
                              {formatWhen(s.saved_at) || formatSize(s.size_bytes)}
                            </span>
                          </div>
                        </button>
                        <button
                          type="button"
                          className="save-item-hide-btn"
                          title={`Hide ${displayLabel} from list (keeps local file)`}
                          aria-label={`Hide ${displayLabel} from Savewell list`}
                          onClick={() => onHideSave(s.path, displayLabel)}
                        >
                          <X size={11} />
                        </button>
                      </div>
                    );
                  })}
              </div>
            );
          })
        )}

        {hiddenCount > 0 && (
          <button
            type="button"
            className="hidden-restore-btn"
            onClick={onRestoreHidden}
            title="Restore games and saves removed from Savewell's list"
          >
            <Eye size={13} />
            <span>
              {hiddenCount} hidden · Restore
            </span>
          </button>
        )}
      </div>

      <div className="sidebar-footer">
        <button
          type="button"
          className="btn btn-quiet btn-full"
          onClick={onOpenAgentSheet}
        >
          <Terminal size={15} />
          <span>Use with an AI assistant</span>
        </button>
      </div>
    </aside>
  );
}
