import { useMemo, useState } from "react";
import {
  ArrowRight,
  Eye,
  EyeOff,
  FolderOpen,
  FolderPlus,
  FolderSearch,
  Gamepad2,
  Search,
  Unlink,
} from "lucide-react";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import type { DiscoveredSave } from "../types/save";

interface LibraryViewProps {
  saves: DiscoveredSave[];
  hiddenCount: number;
  loading: boolean;
  onOpenSave: (path: string) => void;
  onRevealPath: (path: string) => void;
  onHideGame: (gameName: string) => void;
  onRemoveGame: (gameName: string, samplePath: string) => void;
  onRestoreHidden: () => void;
  onOpenFile: () => void;
  onAddFolder: () => void;
}

function formatWhen(iso: string | null): string {
  if (!iso) return "Local file";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "Local file";
  const now = new Date();
  const sameDay =
    d.getFullYear() === now.getFullYear() &&
    d.getMonth() === now.getMonth() &&
    d.getDate() === now.getDate();
  if (sameDay) {
    return `Today, ${d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}`;
  }
  return d.toLocaleDateString([], { month: "short", day: "numeric", year: "numeric" });
}

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

export function LibraryView({
  saves,
  hiddenCount,
  loading,
  onOpenSave,
  onRevealPath,
  onHideGame,
  onRemoveGame,
  onRestoreHidden,
  onOpenFile,
  onAddFolder,
}: LibraryViewProps) {
  const [query, setQuery] = useState("");
  const [menu, setMenu] = useState<{ x: number; y: number; items: ContextMenuItem[] } | null>(
    null
  );

  const games = useMemo(() => {
    const map = new Map<string, DiscoveredSave[]>();
    for (const s of saves) {
      const list = map.get(s.game_name) ?? [];
      list.push(s);
      map.set(s.game_name, list);
    }
    const q = query.trim().toLowerCase();
    return Array.from(map.entries())
      .map(([name, list]) => ({
        name,
        latest: list[0],
        count: list.length,
      }))
      .filter(
        (g) =>
          !q ||
          g.name.toLowerCase().includes(q) ||
          (g.latest.character ?? g.latest.file_name).toLowerCase().includes(q)
      );
  }, [saves, query]);

  const openCardMenu = (
    e: React.MouseEvent,
    game: { name: string; latest: DiscoveredSave; count: number }
  ) => {
    e.preventDefault();
    setMenu({
      x: e.clientX,
      y: e.clientY,
      items: [
        {
          id: "open",
          label: "Open latest save",
          icon: <FolderOpen size={14} />,
          onSelect: () => onOpenSave(game.latest.path),
        },
        {
          id: "reveal",
          label: "Reveal folder in Explorer",
          icon: <FolderSearch size={14} />,
          onSelect: () => onRevealPath(game.latest.path),
        },
        {
          id: "hide",
          label: "Hide game from list",
          icon: <EyeOff size={14} />,
          dividerBefore: true,
          onSelect: () => onHideGame(game.name),
        },
        {
          id: "remove",
          label: "Remove game from Savewell",
          icon: <Unlink size={14} />,
          onSelect: () => onRemoveGame(game.name, game.latest.path),
        },
      ],
    });
  };

  return (
    <div className="canvas-inner animate-panel">
      <div className="library-hero">
        <div>
          <h2 className="library-title">Your game saves</h2>
          <p className="library-sub">
            {games.length > 0
              ? `${games.length} ${games.length === 1 ? "game" : "games"} and ${saves.length} saves ready on this computer. Right-click any game or save for more actions.`
              : "Drop any game save or config file onto this window, or add your game folder below."}
          </p>
        </div>
        <div style={{ display: "flex", gap: 8, flexShrink: 0 }}>
          {hiddenCount > 0 && (
            <button type="button" className="btn" onClick={onRestoreHidden}>
              <Eye size={15} />
              <span>Restore hidden ({hiddenCount})</span>
            </button>
          )}
          <button type="button" className="btn" onClick={onAddFolder}>
            <FolderPlus size={15} />
            <span>Add folder</span>
          </button>
          <button type="button" className="btn btn-primary" onClick={onOpenFile}>
            <FolderOpen size={15} />
            <span>Open save file</span>
          </button>
        </div>
      </div>

      {games.length > 0 && (
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <div className="search-field" style={{ flex: 1 }}>
            <Search size={14} className="search-field-icon" />
            <input
              type="search"
              className="input search-field-input"
              placeholder="Filter your games…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
        </div>
      )}

      {loading && games.length === 0 ? (
        <section className="panel">
          <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
            Scanning local save folders…
          </div>
        </section>
      ) : games.length === 0 ? (
        <section className="panel">
          <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
            No matching games found. Click <strong>Open save file</strong> or drag a file directly into Savewell.
          </div>
        </section>
      ) : (
        <div className="library-grid">
          {games.map((g, idx) => (
            <button
              key={g.name}
              type="button"
              className="library-card"
              style={{ ["--stagger" as string]: Math.min(idx, 10) }}
              onClick={() => onOpenSave(g.latest.path)}
              onContextMenu={(e) => openCardMenu(e, g)}
              title="Right-click for game options"
            >
              <div className="library-card-top">
                <span className="library-card-icon" aria-hidden="true">
                  <Gamepad2 size={16} />
                </span>
                <span className="slot-badge">
                  {g.count} {g.count === 1 ? "save" : "saves"}
                </span>
              </div>
              <div className="library-card-body">
                <div className="library-card-name">{g.name}</div>
                <div className="library-card-latest">
                  {g.latest.character ?? g.latest.file_name}
                </div>
              </div>
              <div className="library-card-foot">
                <span>
                  {formatWhen(g.latest.saved_at)} ({formatSize(g.latest.size_bytes)})
                </span>
                <span className="library-open-hint">
                  Open <ArrowRight size={13} />
                </span>
              </div>
            </button>
          ))}
        </div>
      )}

      {menu && (
        <ContextMenu x={menu.x} y={menu.y} items={menu.items} onClose={() => setMenu(null)} />
      )}
    </div>
  );
}
