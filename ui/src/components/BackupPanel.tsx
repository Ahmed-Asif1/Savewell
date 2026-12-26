import { useState } from "react";
import { Camera, FolderOpen, RotateCcw } from "lucide-react";
import type { BackupEntry } from "../types/save";

interface BackupPanelProps {
  backups: BackupEntry[];
  restoringId: string | null;
  snapshotting: boolean;
  onRestore: (id: string) => void;
  onSnapshot: (note: string) => void;
  onOpenFolder: () => void;
}

export function BackupPanel({
  backups,
  restoringId,
  snapshotting,
  onRestore,
  onSnapshot,
  onOpenFolder,
}: BackupPanelProps) {
  const [note, setNote] = useState("");

  const handleCreate = (e: React.FormEvent) => {
    e.preventDefault();
    onSnapshot(note);
    setNote("");
  };

  return (
    <div className="canvas-inner animate-panel">
      <section className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Save history</h2>
            <p className="panel-desc">
              Every time you save, Savewell keeps a verified copy safely outside your game folder. Roll back any change in one click.
            </p>
          </div>
          <button type="button" className="btn btn-sm" onClick={onOpenFolder}>
            <FolderOpen size={14} />
            <span>Open backups folder</span>
          </button>
        </div>

        <form
          onSubmit={handleCreate}
          style={{
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "12px 20px",
            borderBottom: "1px solid var(--color-border)",
            backgroundColor: "var(--color-surface-subtle)",
          }}
        >
          <input
            type="text"
            className="input"
            style={{ flex: 1, height: 32 }}
            placeholder="Optional label for a manual safety snapshot…"
            value={note}
            onChange={(e) => setNote(e.target.value)}
          />
          <button type="submit" className="btn btn-primary btn-sm" disabled={snapshotting}>
            <Camera size={13} />
            <span>{snapshotting ? "Saving snapshot…" : "Snapshot now"}</span>
          </button>
        </form>

        {backups.length === 0 ? (
          <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
            No snapshots yet. Click Snapshot now above, or make an edit and your untouched original will appear here automatically.
          </div>
        ) : (
          <div className="row-list">
            {backups.map((b) => (
              <div className="field-row" key={b.id}>
                <div>
                  <div className="field-label">{b.note ? b.note : b.summary}</div>
                  <div className="field-sub">
                    {new Date(b.created_at).toLocaleString()}
                    {b.note && b.summary && b.note !== b.summary ? ` · ${b.summary}` : ""}
                  </div>
                </div>
                <div className="field-controls">
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={restoringId !== null}
                    onClick={() => onRestore(b.id)}
                  >
                    <RotateCcw size={13} />
                    <span>{restoringId === b.id ? "Restoring…" : "Restore"}</span>
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
