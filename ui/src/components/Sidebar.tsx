import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronRight, FolderOpen, FolderPlus, Moon, RefreshCw, Sun, Terminal } from "lucide-react";
import type { DiscoveredSave } from "../types/save";

interface SidebarProps {
  saves: DiscoveredSave[];
  activePath: string | null;
  loading: boolean;
  theme: "light" | "dark";
  onSelect: (path: string) => void;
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
  activePath,
  loading,
  theme,
  onSelect,
  onOpenAny,
  onAddFolder,
  onRefresh,
  onToggleTheme,
  onOpenAgentSheet,
}: SidebarProps) {
  const [filter, setFilter] = useState("");
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const initializedGroups = useRef(false);
  const searchRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return saves;
    return saves.filter(
      (s) =>
        (s.character ?? s.file_name).toLowerCase().includes(q) ||
        s.game_name.toLowerCase().includes(q) ||
        (s.realm ?? "").toLowerCase().includes(q) ||
        s.slot_label.toLowerCase().includes(q)
    );
  }, [saves, filter]);

  const grouped = useMemo(() => {
    const map = new Map<string, DiscoveredSave[]>();
    for (const s of filtered) {
      const list = map.get(s.game_name) ?? [];
      list.push(s);
      map.set(s.game_name, list);
    }
    return Array.from(map.entries());
  }, [filtered]);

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
        <div className="brand-mark">
          <span className="brand-glyph" aria-hidden="true">
            <SavewellMark />
          </span>
          <span>Savewell</span>
        </div>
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

      {saves.length >= 4 && (
        <div className="sidebar-search">
          <input
            ref={searchRef}
            type="search"
            className="input"
            placeholder="Filter games or saves (Ctrl+K)…"
            aria-label="Filter saves"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
        </div>
      )}

      <div className="sidebar-list">
        {loading && saves.length === 0 ? (
          <div style={{ padding: "12px 8px", fontSize: 12.5, color: "var(--color-ink-muted)" }}>
            Scanning your games…
          </div>
        ) : grouped.length === 0 ? (
          <div style={{ padding: "12px 8px", fontSize: 12.5, color: "var(--color-ink-muted)" }}>
            {saves.length === 0
              ? "Drop any save file here, or click Open file above."
              : "No games or saves match that filter."}
          </div>
        ) : (
          grouped.map(([gameName, list]) => {
            const isOpen = filter.trim().length > 0 || !collapsed.has(gameName);
            return (
              <div key={gameName}>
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

                {isOpen &&
                  list.map((s) => {
                    const isActive = activePath === s.path;
                    const isLatest = s.slot_label === "Latest";
                    return (
                      <button
                        key={s.path}
                        type="button"
                        className={`save-item ${isActive ? "is-active" : ""}`}
                        onClick={() => onSelect(s.path)}
                      >
                        <div className="save-item-top">
                          <span className="save-item-name">
                            {s.character ?? s.file_name}
                          </span>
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
                    );
                  })}
              </div>
            );
          })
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
