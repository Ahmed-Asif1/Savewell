import { useEffect, useMemo, useRef, useState } from "react";
import {
  Camera,
  FileJson,
  FolderOpen,
  FolderPlus,
  GitCompare,
  LayoutGrid,
  Moon,
  Search,
  Sun,
  Terminal,
} from "lucide-react";
import type { DiscoveredSave } from "../types/save";

export interface PaletteCommand {
  id: string;
  group: "Actions" | "Saves";
  title: string;
  subtitle: string;
  icon: React.ReactNode;
  run: () => void;
}

interface CommandPaletteProps {
  saves: DiscoveredSave[];
  hasSession: boolean;
  theme: "light" | "dark";
  onClose: () => void;
  onSelectSave: (path: string) => void;
  onGoLibrary: () => void;
  onOpenFile: () => void;
  onAddFolder: () => void;
  onToggleTheme: () => void;
  onOpenAgent: () => void;
  onSnapshot: () => void;
  onExportJson: () => void;
  onOpenFieldFinder: () => void;
}

export function CommandPalette({
  saves,
  hasSession,
  theme,
  onClose,
  onSelectSave,
  onGoLibrary,
  onOpenFile,
  onAddFolder,
  onToggleTheme,
  onOpenAgent,
  onSnapshot,
  onExportJson,
  onOpenFieldFinder,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const items = useMemo<PaletteCommand[]>(() => {
    const actions: PaletteCommand[] = [
      {
        id: "act-library",
        group: "Actions",
        title: "Open Game Library",
        subtitle: "View all auto-detected games as cards",
        icon: <LayoutGrid size={15} />,
        run: onGoLibrary,
      },
      {
        id: "act-open",
        group: "Actions",
        title: "Open any save file…",
        subtitle: "Browse your computer for a save or config file",
        icon: <FolderOpen size={15} />,
        run: onOpenFile,
      },
      {
        id: "act-folder",
        group: "Actions",
        title: "Add a game save folder…",
        subtitle: "Include a custom folder in auto-discovery",
        icon: <FolderPlus size={15} />,
        run: onAddFolder,
      },
      ...(hasSession
        ? [
            {
              id: "act-snapshot",
              group: "Actions" as const,
              title: "Create safety snapshot now",
              subtitle: "Save a verified backup copy before experimenting",
              icon: <Camera size={15} />,
              run: onSnapshot,
            },
            {
              id: "act-finder",
              group: "Actions" as const,
              title: "Open Field Finder",
              subtitle: "Compare two saves to locate any hidden stat",
              icon: <GitCompare size={15} />,
              run: onOpenFieldFinder,
            },
            {
              id: "act-export",
              group: "Actions" as const,
              title: "Copy readable JSON",
              subtitle: "Decode the open save and copy clean JSON to clipboard",
              icon: <FileJson size={15} />,
              run: onExportJson,
            },
          ]
        : []),
      {
        id: "act-theme",
        group: "Actions",
        title: theme === "light" ? "Switch to Dark appearance" : "Switch to Light appearance",
        subtitle: "Toggle between Cupertino Light and Graphite Dark",
        icon: theme === "light" ? <Moon size={15} /> : <Sun size={15} />,
        run: onToggleTheme,
      },
      {
        id: "act-agent",
        group: "Actions",
        title: "Connect an AI assistant (MCP)",
        subtitle: "Check local server health and copy setup config",
        icon: <Terminal size={15} />,
        run: onOpenAgent,
      },
    ];

    const saveItems: PaletteCommand[] = saves.slice(0, 60).map((s) => ({
      id: `save-${s.path}`,
      group: "Saves",
      title: s.character ?? s.file_name,
      subtitle: `${s.game_name} (${s.slot_label})`,
      icon: <FolderOpen size={15} />,
      run: () => onSelectSave(s.path),
    }));

    const q = query.trim().toLowerCase();
    const all = [...actions, ...saveItems];
    if (!q) return [...actions, ...saveItems.slice(0, 12)];
    return all.filter(
      (i) => i.title.toLowerCase().includes(q) || i.subtitle.toLowerCase().includes(q)
    );
  }, [
    saves,
    hasSession,
    theme,
    query,
    onSelectSave,
    onGoLibrary,
    onOpenFile,
    onAddFolder,
    onToggleTheme,
    onOpenAgent,
    onSnapshot,
    onExportJson,
    onOpenFieldFinder,
  ]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setActiveIndex((i) => Math.min(items.length - 1, i + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActiveIndex((i) => Math.max(0, i - 1));
    } else if (e.key === "Enter" && items[activeIndex]) {
      e.preventDefault();
      items[activeIndex].run();
      onClose();
    } else if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  };

  return (
    <div
      className="sheet-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="palette" onKeyDown={handleKeyDown}>
        <div className="palette-input-row">
          <Search size={16} style={{ color: "var(--color-ink-muted)", flexShrink: 0 }} />
          <input
            ref={inputRef}
            type="text"
            className="palette-input"
            placeholder="Jump to a game, save, or action…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <span className="kbd">Esc</span>
        </div>

        <div className="palette-list" role="listbox">
          {items.length === 0 ? (
            <div style={{ padding: "20px", textAlign: "center", color: "var(--color-ink-muted)" }}>
              Nothing matched "{query}".
            </div>
          ) : (
            items.map((item, idx) => (
              <button
                key={item.id}
                type="button"
                role="option"
                aria-selected={idx === activeIndex}
                className={`palette-item ${idx === activeIndex ? "is-selected" : ""}`}
                onMouseEnter={() => setActiveIndex(idx)}
                onClick={() => {
                  item.run();
                  onClose();
                }}
              >
                <span className="palette-item-icon">{item.icon}</span>
                <span className="palette-item-text">
                  <span className="palette-item-title">{item.title}</span>
                  <span className="palette-item-sub">{item.subtitle}</span>
                </span>
                <span className="slot-badge">{item.group}</span>
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
