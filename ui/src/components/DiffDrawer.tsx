import { useState } from "react";
import { AlertTriangle, ShieldCheck, X } from "lucide-react";
import type { PatchPreview } from "../types/save";

interface DiffDrawerProps {
  preview: PatchPreview;
  saving: boolean;
  onClose: () => void;
  onCommit: (note: string, forceIfRunning: boolean) => void;
}

export function DiffDrawer({
  preview,
  saving,
  onClose,
  onCommit,
}: DiffDrawerProps) {
  const [note, setNote] = useState("");
  const [forceOverride, setForceOverride] = useState(false);
  const warnings = preview.diffs.filter((d) => d.warning);
  const blockedByRunning = preview.game_running && !forceOverride;

  return (
    <div className="sheet-backdrop" role="dialog" aria-modal="true" aria-label="Review changes">
      <div className="sheet">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Review your changes</h2>
            <p className="panel-desc">
              Only the values below will change. Your original save is backed up automatically first.
            </p>
          </div>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>

        <div className="sheet-body">
          {preview.game_running && (
            <div className="notice notice-warning">
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 8, fontWeight: 500 }}>
                  <AlertTriangle size={16} />
                  <span>The game is currently open. Close it before saving so your edits stick.</span>
                </div>
                <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
                  <input
                    type="checkbox"
                    checked={forceOverride}
                    onChange={(e) => setForceOverride(e.target.checked)}
                  />
                  <span>Save anyway (only if you know the game won’t overwrite this slot)</span>
                </label>
              </div>
            </div>
          )}

          {warnings.length > 0 && (
            <div className="notice notice-warning">
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <AlertTriangle size={16} />
                <span>
                  {warnings.length} {warnings.length === 1 ? "change includes" : "changes include"} a
                  balance note below.
                </span>
              </div>
            </div>
          )}

          <div className="panel">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Setting</th>
                  <th>Before</th>
                  <th>After</th>
                </tr>
              </thead>
              <tbody>
                {preview.diffs.map((d) => (
                  <tr key={d.pointer}>
                    <td>
                      <div style={{ fontWeight: 500 }}>{d.label}</div>
                      {d.warning && (
                        <div style={{ fontSize: 12, color: "var(--color-warning)", marginTop: 4 }}>
                          {d.warning}
                        </div>
                      )}
                    </td>
                    <td className="tabular" style={{ color: "var(--color-ink-muted)" }}>
                      {d.before_display}
                    </td>
                    <td className="tabular" style={{ fontWeight: 600, color: "var(--color-accent)" }}>
                      {d.after_display}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <label style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <span style={{ fontSize: 12.5, color: "var(--color-ink-secondary)" }}>
              Note for your history (optional)
            </span>
            <input
              type="text"
              className="input"
              placeholder="e.g. Gentle early boost"
              value={note}
              onChange={(e) => setNote(e.target.value)}
            />
          </label>
        </div>

        <div className="sheet-foot">
          <button type="button" className="btn" onClick={onClose} disabled={saving}>
            Keep editing
          </button>
          <button
            type="button"
            className="btn btn-primary"
            onClick={() => onCommit(note, forceOverride)}
            disabled={saving || preview.diffs.length === 0 || blockedByRunning}
          >
            <ShieldCheck size={15} />
            <span>{saving ? "Saving safely…" : "Back up and save"}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
