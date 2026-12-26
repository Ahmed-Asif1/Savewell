import { useCallback, useEffect, useState } from "react";
import { AlertTriangle, Check, CheckCircle2, Copy, RefreshCw, X } from "lucide-react";
import { checkMcpHealth, getAgentInfo } from "../lib/tauri";
import type { AgentConnectionInfo, McpHealthStatus } from "../types/save";

interface AgentModalProps {
  onClose: () => void;
}

export function AgentModal({ onClose }: AgentModalProps) {
  const [info, setInfo] = useState<AgentConnectionInfo | null>(null);
  const [health, setHealth] = useState<McpHealthStatus | null>(null);
  const [checking, setChecking] = useState(true);
  const [copied, setCopied] = useState<"mcp" | "cli" | null>(null);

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

  return (
    <div className="sheet-backdrop" role="dialog" aria-modal="true" aria-label="Connect an AI assistant">
      <div className="sheet">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Use with an AI assistant</h2>
            <p className="panel-desc">
              Let Antigravity, Claude Code, Codex, or Cursor inspect, compare, and safely update approved save folders for you.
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
                ? `${info.sample_cli}\n"${info.cli_path}" inspect "<save-path>"\n"${info.cli_path}" compare "<before-save>" "<after-save>"`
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
