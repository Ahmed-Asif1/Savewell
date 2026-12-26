import { useCallback, useEffect, useState } from "react";
import { AlertTriangle, Check, CheckCircle2, Copy, Plug, RefreshCw, X } from "lucide-react";
import { autoConnectAiEditors, checkMcpHealth, getAgentInfo } from "../lib/tauri";
import type { AgentConnectionInfo, EditorConnectEntry, McpHealthStatus } from "../types/save";

interface AgentModalProps {
  onClose: () => void;
}

export function AgentModal({ onClose }: AgentModalProps) {
  const [info, setInfo] = useState<AgentConnectionInfo | null>(null);
  const [health, setHealth] = useState<McpHealthStatus | null>(null);
  const [checking, setChecking] = useState(true);
  const [copied, setCopied] = useState<"mcp" | "cli" | null>(null);
  const [compactMode, setCompactMode] = useState(false);
  const [connecting, setConnecting] = useState(false);
  const [connectResults, setConnectResults] = useState<EditorConnectEntry[] | null>(null);
  const [connectError, setConnectError] = useState<string | null>(null);

  const runCheck = useCallback(async () => {
    setChecking(true);
    try {
      const status = await checkMcpHealth();
      setHealth(status);
    } catch (e) {
      setHealth({
        ok: false,
        binary_path: "savewell-cli",
        tool_count: 0,
        tools: [],
        error: String(e),
      });
    } finally {
      setChecking(false);
    }
  }, []);

  useEffect(() => {
    getAgentInfo()
      .then(setInfo)
      .catch(() =>
        setInfo({
          cli_command: "savewell-cli mcp",
          cli_path: "savewell-cli",
          mcp_json: JSON.stringify(
            { mcpServers: { savewell: { command: "savewell-cli", args: ["mcp"] } } },
            null,
            2
          ),
          sample_cli: "savewell-cli discover --json",
        })
      );
    runCheck();
  }, [runCheck]);

  const copyText = async (text: string, which: "mcp" | "cli") => {
    await navigator.clipboard.writeText(text);
    setCopied(which);
    window.setTimeout(() => setCopied(null), 1800);
  };

  const handleAutoConnect = async () => {
    setConnecting(true);
    setConnectError(null);
    try {
      const res = await autoConnectAiEditors(compactMode);
      setConnectResults(res);
    } catch (e) {
      setConnectError(String(e));
    } finally {
      setConnecting(false);
    }
  };

  return (
    <div className="sheet-backdrop" role="dialog" aria-modal="true" aria-label="Connect an AI assistant">
      <div className="sheet">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Use with an AI assistant</h2>
            <p className="panel-desc">
              Let Antigravity, Claude Desktop, Claude Code, Cursor, or Windsurf inspect, compare, and safely update approved save folders for you.
            </p>
          </div>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>

        <div className="sheet-body">
          {/* Live MCP Health Check */}
          <div className={`notice ${health?.ok ? "notice-success" : "notice-warning"}`}>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              {health?.ok ? <CheckCircle2 size={16} /> : <AlertTriangle size={16} />}
              <span>
                {checking
                  ? "Checking local assistant server…"
                  : health?.ok
                    ? `Assistant server verified · ${health.tool_count} safe tools ready`
                    : health?.error ?? "Assistant server binary not found alongside Savewell"}
              </span>
            </div>
            <button type="button" className="btn btn-sm" onClick={runCheck} disabled={checking}>
              <RefreshCw size={12} />
              <span>Re-check</span>
            </button>
          </div>

          {/* 1-Click Auto-Connect Installed Editors */}
          <div className="panel" style={{ padding: 14, display: "flex", flexDirection: "column", gap: 10 }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12, flexWrap: "wrap" }}>
              <div>
                <div style={{ fontSize: 13.5, fontWeight: 600 }}>One-click editor setup</div>
                <div style={{ fontSize: 12.5, color: "var(--color-ink-muted)" }}>
                  Safely adds Savewell to detected Cursor, Claude, Antigravity, and Windsurf configs.
                </div>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <label style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12.5, color: "var(--color-ink-muted)" }}>
                  <input
                    type="checkbox"
                    checked={compactMode}
                    onChange={(e) => setCompactMode(e.target.checked)}
                  />
                  <span>Compact (6 tools)</span>
                </label>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={handleAutoConnect}
                  disabled={connecting || !health?.ok}
                >
                  <Plug size={13} />
                  <span>{connecting ? "Connecting…" : "Auto-connect editors"}</span>
                </button>
              </div>
            </div>

            {connectError && <div className="notice notice-danger">{connectError}</div>}
            {connectResults !== null && (
              <div style={{ fontSize: 12.5, display: "flex", flexDirection: "column", gap: 4 }}>
                {connectResults.length === 0 ? (
                  <span style={{ color: "var(--color-ink-muted)" }}>
                    No installed AI editor config folders detected automatically. Use the copy-paste setup below.
                  </span>
                ) : (
                  connectResults.map((entry) => (
                    <div key={`${entry.client}-${entry.config_path}`} style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
                      <span>
                        <strong>{entry.client}</strong> · {entry.status.replace(/_/g, " ")}
                      </span>
                      <span className="mono" style={{ color: "var(--color-ink-muted)", fontSize: 11.5 }}>
                        {entry.config_path}
                      </span>
                    </div>
                  ))
                )}
              </div>
            )}
          </div>

          {health?.ok && health.tools.length > 0 && (
            <div className="chip-grid" aria-label="Verified MCP tools">
              {health.tools.map((t) => (
                <span key={t} className="slot-badge">
                  {t.replace(/_/g, " ")}
                </span>
              ))}
            </div>
          )}

          <div>
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                marginBottom: 8,
              }}
            >
              <span style={{ fontSize: 13, fontWeight: 500 }}>Assistant setup (MCP)</span>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => info && copyText(info.mcp_json, "mcp")}
              >
                {copied === "mcp" ? <Check size={13} /> : <Copy size={13} />}
                <span>{copied === "mcp" ? "Copied" : "Copy setup"}</span>
              </button>
            </div>
            <pre className="code-block">{info?.mcp_json ?? "Loading…"}</pre>
          </div>

          <div>
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                marginBottom: 8,
              }}
            >
              <span style={{ fontSize: 13, fontWeight: 500 }}>Command line</span>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => info && copyText(info.sample_cli, "cli")}
              >
                {copied === "cli" ? <Check size={13} /> : <Copy size={13} />}
                <span>{copied === "cli" ? "Copied" : "Copy"}</span>
              </button>
            </div>
            <pre className="code-block">
              {info
                ? `${info.sample_cli}\n"${info.cli_path}" connect --auto\n"${info.cli_path}" inspect "<save-path>"\n"${info.cli_path}" compare "<before-save>" "<after-save>"`
                : "Loading…"}
            </pre>
          </div>
        </div>

        <div className="sheet-foot">
          <button type="button" className="btn btn-primary" onClick={onClose}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
