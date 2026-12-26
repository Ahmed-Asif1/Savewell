import { useEffect, useMemo, useState } from "react";
import {
  ChevronRight,
  GitCompare,
  Pin,
  RotateCcw,
  Search,
  TrendingDown,
  TrendingUp,
} from "lucide-react";
import { compareTwoSaves, listChildren, pickSaveFile, searchSave } from "../lib/tauri";
import type {
  CompareChange,
  PatchOp,
  SearchHit,
  SmartField,
  SmartSummary,
  TreeNodeSummary,
} from "../types/save";

export type UniversalTab = "overview" | "browse" | "finder";

interface PinnedField {
  pointer: string;
  label: string;
  value_kind: string;
  raw_value: string;
}

interface GenericInspectorProps {
  currentPath: string;
  gameKey: string;
  technicalFormat: string;
  smart: SmartSummary | null;
  rootChildren: TreeNodeSummary[];
  pending: Map<string, PatchOp>;
  activeTab?: UniversalTab;
  showInternalTabs?: boolean;
  onStage: (op: PatchOp) => void;
  onUnstage: (pointer: string) => void;
}

function loadPins(gameKey: string): PinnedField[] {
  try {
    const raw = window.localStorage.getItem(`savewell.pins.${gameKey}`);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function savePins(gameKey: string, pins: PinnedField[]) {
  try {
    window.localStorage.setItem(`savewell.pins.${gameKey}`, JSON.stringify(pins));
  } catch {
    // Ignore storage quota errors
  }
}

function bumpNumber(raw: string, multiplier: number, addFloor = 0): number | null {
  const n = Number(raw);
  if (Number.isNaN(n)) return null;
  if (Number.isInteger(n)) {
    const next = Math.round(n * multiplier);
    return next === n ? n + Math.max(1, addFloor) : next;
  }
  return Number((n * multiplier).toFixed(2));
}

function formatHeroNumber(raw: string, kind: string): string {
  if (kind !== "number") return raw;
  const n = Number(raw);
  if (Number.isNaN(n)) return raw;
  if (Math.abs(n) >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (Math.abs(n) >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  return n.toLocaleString();
}

export function GenericInspector({
  currentPath,
  gameKey,
  technicalFormat,
  smart,
  rootChildren,
  pending,
  activeTab,
  showInternalTabs = true,
  onStage,
  onUnstage,
}: GenericInspectorProps) {
  const [internalTab, setInternalTab] = useState<UniversalTab>(
    smart && smart.highlights.length > 0 ? "overview" : "browse"
  );
  const tab = activeTab ?? internalTab;

  const [categoryFilter, setCategoryFilter] = useState<string>("All");
  const [pins, setPins] = useState<PinnedField[]>(() => loadPins(gameKey));

  const [pointer, setPointer] = useState("");
  const [nodes, setNodes] = useState<TreeNodeSummary[]>(rootChildren);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);

  const [otherPath, setOtherPath] = useState<string | null>(null);
  const [comparing, setComparing] = useState(false);
  const [compareResults, setCompareResults] = useState<CompareChange[] | null>(null);
  const [compareError, setCompareError] = useState<string | null>(null);
  const [diffMode, setDiffMode] = useState<"all" | "up" | "down" | "numbers">("all");
  const [diffFilter, setDiffFilter] = useState("");

  useEffect(() => {
    setPins(loadPins(gameKey));
  }, [gameKey]);

  useEffect(() => {
    setPointer("");
    setHits(null);
    setQuery("");
    setCategoryFilter("All");
    if (rootChildren.length > 0) {
      setNodes(rootChildren);
      return;
    }
    setLoading(true);
    listChildren("", 0, 250)
      .then(setNodes)
      .finally(() => setLoading(false));
  }, [currentPath, rootChildren]);

  const togglePin = (item: PinnedField) => {
    setPins((prev) => {
      const exists = prev.some((p) => p.pointer === item.pointer);
      const next = exists
        ? prev.filter((p) => p.pointer !== item.pointer)
        : [item, ...prev].slice(0, 24);
      savePins(gameKey, next);
      return next;
    });
  };

  const isPinned = (ptr: string) => pins.some((p) => p.pointer === ptr);

  const navigate = async (nextPointer: string) => {
    setLoading(true);
    setHits(null);
    try {
      const next = await listChildren(nextPointer, 0, 250);
      setPointer(nextPointer);
      setNodes(next);
    } finally {
      setLoading(false);
    }
  };

  const runSearch = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!query.trim()) {
      setHits(null);
      return;
    }
    setLoading(true);
    try {
      const res = await searchSave(query.trim(), 60);
      setHits(res);
    } finally {
      setLoading(false);
    }
  };

  const pickAndCompare = async () => {
    const picked = await pickSaveFile("Pick an earlier save to compare against");
    if (!picked) return;
    setOtherPath(picked);
    setComparing(true);
    setCompareError(null);
    try {
      const diffs = await compareTwoSaves(picked, currentPath, 120);
      setCompareResults(diffs);
    } catch (e) {
      setCompareError(String(e));
    } finally {
      setComparing(false);
    }
  };

  const stagePrimitive = (
    ptr: string,
    label: string,
    kind: string,
    raw: string,
    originalRaw: string | null
  ) => {
    let parsed: unknown = raw;
    if (kind === "number") {
      const n = Number(raw);
      if (Number.isNaN(n)) return;
      parsed = n;
    } else if (kind === "toggle") {
      parsed = raw === "true";
    }
    if (String(parsed) === String(originalRaw ?? "")) {
      onUnstage(ptr);
    } else {
      onStage({ op: "set", pointer: ptr, value: parsed, label });
    }
  };

  // Merge user-pinned fields + smart detected fields cleanly
  const overviewCards = useMemo(() => {
    const base: SmartField[] = smart?.highlights ?? [];
    if (categoryFilter === "Pinned") {
      return pins.map((p) => {
        const match = base.find((b) => b.pointer === p.pointer);
        return (
          match ?? {
            pointer: p.pointer,
            label: p.label,
            context: "Pinned",
            category: "Pinned",
            value_kind: p.value_kind,
            raw_value: p.raw_value,
            is_large_int: false,
            editable: true,
          }
        );
      });
    }
    if (categoryFilter === "All") {
      const pinnedExtras: SmartField[] = pins
        .filter((p) => !base.some((b) => b.pointer === p.pointer))
        .map((p) => ({
          pointer: p.pointer,
          label: p.label,
          context: "Pinned",
          category: "Pinned",
          value_kind: p.value_kind,
          raw_value: p.raw_value,
          is_large_int: false,
          editable: true,
        }));
      return [...pinnedExtras, ...base];
    }
    return base.filter((f) => f.category === categoryFilter);
  }, [smart, pins, categoryFilter]);

  const heroMetrics = useMemo(() => {
    const list = smart?.highlights ?? [];
    const picked = list.slice(0, 3).map((h) => ({
      label: h.label,
      value: formatHeroNumber(h.raw_value, h.value_kind),
      sub: h.context ?? h.category,
    }));
    picked.push({
      label: "Format",
      value: technicalFormat,
      sub: smart ? `${smart.field_count} values · ${smart.group_count} sections` : "Universal inspector",
    });
    return picked;
  }, [smart, technicalFormat]);

  const filteredDiffs = useMemo(() => {
    if (!compareResults) return null;
    const q = diffFilter.trim().toLowerCase();
    return compareResults.filter((c) => {
      if (q) {
        const hay = `${c.pointer} ${c.before ?? ""} ${c.after ?? ""}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      if (diffMode === "all") return true;
      const a = Number(c.before);
      const b = Number(c.after);
      const bothNum =
        c.before !== null &&
        c.after !== null &&
        !Number.isNaN(a) &&
        !Number.isNaN(b) &&
        c.before.trim() !== "" &&
        c.after.trim() !== "";
      if (diffMode === "numbers") return bothNum;
      if (diffMode === "up") return bothNum && b > a;
      if (diffMode === "down") return bothNum && b < a;
      return true;
    });
  }, [compareResults, diffMode, diffFilter]);

  const segments = pointer ? pointer.slice(1).split("/") : [];

  const rows = hits
    ? hits.map((h) => ({
        pointer: h.pointer,
        label: h.label,
        kind: h.value_kind,
        preview: h.preview,
        editable: !h.is_large_int && h.value_kind !== "group" && h.value_kind !== "list",
        isLargeInt: h.is_large_int,
        rawValue: h.raw_value,
      }))
    : nodes.map((n) => ({
        pointer: n.pointer,
        label: n.label,
        kind: n.value_kind,
        preview: n.preview,
        editable: n.editable,
        isLargeInt: n.is_large_int,
        rawValue: n.raw_value,
      }));

  return (
    <div className="canvas-inner animate-panel">
      {showInternalTabs && (
        <nav className="subtabs" aria-label="Universal tools">
          <button
            type="button"
            className={`subtab ${tab === "overview" ? "is-active" : ""}`}
            onClick={() => setInternalTab("overview")}
          >
            Overview
          </button>
          <button
            type="button"
            className={`subtab ${tab === "browse" ? "is-active" : ""}`}
            onClick={() => setInternalTab("browse")}
          >
            All fields
          </button>
          <button
            type="button"
            className={`subtab ${tab === "finder" ? "is-active" : ""}`}
            onClick={() => setInternalTab("finder")}
          >
            Field Finder
          </button>
        </nav>
      )}

      {/* TAB 1: CLARIS SMART OVERVIEW */}
      {tab === "overview" && (
        <div className="animate-panel" style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <div className="summary-strip" aria-label="Save summary">
            {heroMetrics.map((m, idx) => (
              <div
                className="summary-cell"
                key={`${m.label}-${idx}`}
                style={{ ["--stagger" as string]: idx }}
              >
                <div className="summary-label">{m.label}</div>
                <div className="summary-value">{m.value}</div>
                <div className="summary-sub">{m.sub}</div>
              </div>
            ))}
          </div>

          <div className="filter-strip" aria-label="Filter detected fields">
            {["All", ...(pins.length > 0 ? ["Pinned"] : []), ...(smart?.categories ?? [])].map(
              (cat) => (
                <button
                  key={cat}
                  type="button"
                  className={`chip ${categoryFilter === cat ? "is-selected" : ""}`}
                  onClick={() => setCategoryFilter(cat)}
                >
                  {cat === "Pinned" ? `Pinned (${pins.length})` : cat}
                </button>
              )
            )}
          </div>

          {overviewCards.length === 0 ? (
            <section className="panel">
              <div className="panel-body" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
                <div style={{ fontWeight: 600 }}>No standard stat names detected automatically</div>
                <div style={{ color: "var(--color-ink-muted)", fontSize: 13 }}>
                  Some games store stats inside numbered arrays or custom keys. Use{" "}
                  <strong>Field Finder</strong> to compare two saves and isolate any stat in seconds,
                  or browse <strong>All fields</strong> and pin your favorites here.
                </div>
              </div>
            </section>
          ) : (
            <div className="smart-grid">
              {overviewCards.map((field, idx) => {
                const staged = pending.get(field.pointer);
                const val =
                  staged && staged.op === "set" ? String(staged.value ?? "") : field.raw_value;
                const pinned = isPinned(field.pointer);
                return (
                  <div
                    className="smart-card"
                    key={field.pointer}
                    style={{ ["--stagger" as string]: Math.min(idx, 8) }}
                  >
                    <div className="smart-card-top">
                      <span className="smart-cat">{field.category}</span>
                      <div className="smart-card-actions">
                        {staged && (
                          <button
                            type="button"
                            className="undo-chip"
                            aria-label={`Reset ${field.label}`}
                            title={`Reset ${field.label} to ${field.raw_value}`}
                            onClick={() => onUnstage(field.pointer)}
                          >
                            <RotateCcw size={11} />
                          </button>
                        )}
                        <button
                          type="button"
                          className={`pin-btn ${pinned ? "is-pinned" : ""}`}
                          aria-label={pinned ? `Unpin ${field.label}` : `Pin ${field.label}`}
                          title={pinned ? "Unpin from favorites" : "Pin to top for this game"}
                          onClick={() =>
                            togglePin({
                              pointer: field.pointer,
                              label: field.label,
                              value_kind: field.value_kind,
                              raw_value: field.raw_value,
                            })
                          }
                        >
                          <Pin size={12} />
                        </button>
                      </div>
                    </div>

                    <div>
                      {field.context && (
                        <div className="smart-context" title={field.pointer}>
                          {field.context}
                        </div>
                      )}
                      <div className="smart-label" title={field.label}>
                        {field.label}
                      </div>
                    </div>

                    <div className="smart-input-row">
                      {!field.editable ? (
                        <span className="summary-value" style={{ fontSize: 15 }}>
                          {field.raw_value}
                        </span>
                      ) : field.value_kind === "toggle" ? (
                        <select
                          className="select"
                          aria-label={field.label}
                          value={val}
                          onChange={(e) =>
                            stagePrimitive(
                              field.pointer,
                              field.label,
                              "toggle",
                              e.target.value,
                              field.raw_value
                            )
                          }
                        >
                          <option value="true">Yes</option>
                          <option value="false">No</option>
                        </select>
                      ) : (
                        <input
                          type={field.value_kind === "number" ? "number" : "text"}
                          step="any"
                          aria-label={field.label}
                          className={`input ${field.value_kind === "number" ? "tabular" : ""}`}
                          value={val}
                          onChange={(e) =>
                            stagePrimitive(
                              field.pointer,
                              field.label,
                              field.value_kind,
                              e.target.value,
                              field.raw_value
                            )
                          }
                        />
                      )}
                    </div>

                    {field.editable && field.value_kind === "number" && (
                      <div className="quick-bump-row" aria-label={`Quick adjust ${field.label}`}>
                        {[
                          { label: "+10%", mult: 1.1, floor: 1 },
                          { label: "+50%", mult: 1.5, floor: 5 },
                          { label: "×2", mult: 2.0, floor: 10 },
                        ].map((b) => (
                          <button
                            key={b.label}
                            type="button"
                            className="quick-bump"
                            onClick={() => {
                              const next = bumpNumber(val, b.mult, b.floor);
                              if (next !== null) {
                                stagePrimitive(
                                  field.pointer,
                                  field.label,
                                  "number",
                                  String(next),
                                  field.raw_value
                                );
                              }
                            }}
                          >
                            {b.label}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* TAB 2: ALL SAVE FIELDS */}
      {tab === "browse" && (
        <section className="panel animate-panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Browse all save values</h2>
              <p className="panel-desc">
                Simple values appear first. Pin any field to keep it in your Overview for this game.
              </p>
            </div>
            <form onSubmit={runSearch} style={{ display: "flex", gap: 8 }}>
              <input
                type="search"
                className="input input-wide"
                placeholder="Search any name or number…"
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  if (!e.target.value.trim()) setHits(null);
                }}
              />
              <button type="submit" className="btn">
                <Search size={14} />
                <span>Search</span>
              </button>
            </form>
          </div>

          {!hits && (
            <div
              style={{
                padding: "10px 20px",
                borderBottom: "1px solid var(--color-border)",
                display: "flex",
                alignItems: "center",
                flexWrap: "wrap",
                gap: 4,
                fontSize: 12.5,
              }}
            >
              <button type="button" className="btn btn-quiet btn-sm" onClick={() => navigate("")}>
                Top
              </button>
              {segments.map((seg, idx) => {
                const target = "/" + segments.slice(0, idx + 1).join("/");
                return (
                  <span key={target} style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                    <ChevronRight size={13} style={{ color: "var(--color-ink-muted)" }} />
                    <button
                      type="button"
                      className="btn btn-quiet btn-sm"
                      onClick={() => navigate(target)}
                    >
                      {seg.replace(/~1/g, "/").replace(/~0/g, "~")}
                    </button>
                  </span>
                );
              })}
            </div>
          )}

          {loading ? (
            <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
              Loading fields…
            </div>
          ) : rows.length === 0 ? (
            <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
              {hits ? "Nothing matched that search." : "Nothing inside this group."}
            </div>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Setting</th>
                  <th>Type</th>
                  <th>Value</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => {
                  const staged = pending.get(r.pointer);
                  const val =
                    staged && staged.op === "set" ? String(staged.value ?? "") : (r.rawValue ?? "");
                  const pinned = isPinned(r.pointer);
                  return (
                    <tr key={r.pointer}>
                      <td>
                        <div style={{ fontWeight: 500 }}>{r.label}</div>
                        {hits && (
                          <div className="mono" style={{ fontSize: 11.5, color: "var(--color-ink-muted)" }}>
                            {r.pointer}
                          </div>
                        )}
                      </td>
                      <td style={{ color: "var(--color-ink-muted)" }}>{r.kind}</td>
                      <td>
                        {r.kind === "group" || r.kind === "list" ? (
                          <button
                            type="button"
                            className="btn btn-sm"
                            onClick={() => navigate(r.pointer)}
                          >
                            <span>{r.preview}</span>
                            <ChevronRight size={14} />
                          </button>
                        ) : r.isLargeInt ? (
                          <span className="mono" style={{ fontSize: 12.5, color: "var(--color-ink-muted)" }}>
                            {r.rawValue} (protected ID)
                          </span>
                        ) : r.kind === "toggle" ? (
                          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                            <select
                              className="select"
                              style={{ height: 30 }}
                              value={val}
                              onChange={(e) =>
                                stagePrimitive(r.pointer, r.label, "toggle", e.target.value, r.rawValue)
                              }
                            >
                              <option value="true">Yes</option>
                              <option value="false">No</option>
                            </select>
                            <button
                              type="button"
                              className={`pin-btn ${pinned ? "is-pinned" : ""}`}
                              aria-label={`Pin ${r.label}`}
                              onClick={() =>
                                togglePin({
                                  pointer: r.pointer,
                                  label: r.label,
                                  value_kind: r.kind,
                                  raw_value: r.rawValue ?? "",
                                })
                              }
                            >
                              <Pin size={12} />
                            </button>
                          </div>
                        ) : (
                          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                            <input
                              type={r.kind === "number" ? "number" : "text"}
                              step="any"
                              className={`input ${r.kind === "number" ? "input-num" : "input-wide"}`}
                              style={{ height: 30 }}
                              value={val}
                              onChange={(e) =>
                                stagePrimitive(r.pointer, r.label, r.kind, e.target.value, r.rawValue)
                              }
                            />
                            {staged && (
                              <>
                                <span className="diff-pill">Edited</span>
                                <button
                                  type="button"
                                  className="undo-chip"
                                  aria-label={`Reset ${r.label}`}
                                  onClick={() => onUnstage(r.pointer)}
                                >
                                  <RotateCcw size={11} />
                                </button>
                              </>
                            )}
                            <button
                              type="button"
                              className={`pin-btn ${pinned ? "is-pinned" : ""}`}
                              aria-label={`Pin ${r.label}`}
                              title={pinned ? "Unpin" : "Pin to Overview"}
                              onClick={() =>
                                togglePin({
                                  pointer: r.pointer,
                                  label: r.label,
                                  value_kind: r.kind,
                                  raw_value: r.rawValue ?? "",
                                })
                              }
                            >
                              <Pin size={12} />
                            </button>
                          </div>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </section>
      )}

      {/* TAB 3: GUIDED FIELD FINDER (2-SAVE STAT ISOLATOR) */}
      {tab === "finder" && (
        <section className="panel animate-panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Field Finder</h2>
              <p className="panel-desc">
                Find any hidden stat in any game without guesswork, then edit and pin it right here.
              </p>
            </div>
            <button
              type="button"
              className="btn btn-primary"
              onClick={pickAndCompare}
              disabled={comparing}
            >
              <GitCompare size={15} />
              <span>{comparing ? "Comparing…" : "Pick earlier save"}</span>
            </button>
          </div>

          <div className="finder-steps">
            <div className="finder-step">
              <span className="finder-step-num">Step 1</span>
              <span className="finder-step-title">Save before changing</span>
              <span className="finder-step-desc">Save your game normally once before spending or earning.</span>
            </div>
            <div className="finder-step">
              <span className="finder-step-num">Step 2</span>
              <span className="finder-step-title">Change one stat in game</span>
              <span className="finder-step-desc">Buy an item, earn gold, or gain XP, then save again.</span>
            </div>
            <div className="finder-step">
              <span className="finder-step-num">Step 3</span>
              <span className="finder-step-title">Edit and pin the match</span>
              <span className="finder-step-desc">Filter by Increased or Decreased, edit directly, and pin it.</span>
            </div>
          </div>

          {compareError && (
            <div className="panel-body">
              <div className="notice notice-danger">{compareError}</div>
            </div>
          )}

          {compareResults !== null && (
            <div
              style={{
                padding: "12px 20px",
                borderBottom: "1px solid var(--color-border)",
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                flexWrap: "wrap",
                gap: 8,
              }}
            >
              <div className="filter-strip">
                <button
                  type="button"
                  className={`chip ${diffMode === "all" ? "is-selected" : ""}`}
                  onClick={() => setDiffMode("all")}
                >
                  All ({compareResults.length})
                </button>
                <button
                  type="button"
                  className={`chip ${diffMode === "up" ? "is-selected" : ""}`}
                  onClick={() => setDiffMode("up")}
                >
                  <TrendingUp size={12} style={{ marginRight: 4 }} />
                  Increased
                </button>
                <button
                  type="button"
                  className={`chip ${diffMode === "down" ? "is-selected" : ""}`}
                  onClick={() => setDiffMode("down")}
                >
                  <TrendingDown size={12} style={{ marginRight: 4 }} />
                  Decreased
                </button>
                <button
                  type="button"
                  className={`chip ${diffMode === "numbers" ? "is-selected" : ""}`}
                  onClick={() => setDiffMode("numbers")}
                >
                  Numbers only
                </button>
              </div>
              <input
                type="search"
                className="input"
                style={{ height: 32, width: 200 }}
                placeholder="Filter by field or value…"
                value={diffFilter}
                onChange={(e) => setDiffFilter(e.target.value)}
              />
            </div>
          )}

          {filteredDiffs === null ? (
            <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
              Click <strong>Pick earlier save</strong> above to compare against your currently open save.
            </div>
          ) : filteredDiffs.length === 0 ? (
            <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
              No matching changes found between this save and {otherPath}.
            </div>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Field</th>
                  <th>Earlier</th>
                  <th>Edit current value</th>
                </tr>
              </thead>
              <tbody>
                {filteredDiffs.map((c) => {
                  const staged = pending.get(c.pointer);
                  const currentVal =
                    staged && staged.op === "set" ? String(staged.value ?? "") : (c.after ?? "");
                  const isNumeric =
                    c.after !== null && c.after.trim() !== "" && !Number.isNaN(Number(c.after));
                  const label = c.pointer.split("/").filter(Boolean).pop() ?? c.pointer;
                  const pinned = isPinned(c.pointer);
                  return (
                    <tr key={c.pointer}>
                      <td>
                        <div style={{ fontWeight: 500 }}>{label}</div>
                        <div className="mono" style={{ fontSize: 11.5, color: "var(--color-ink-muted)" }}>
                          {c.pointer}
                        </div>
                      </td>
                      <td className="tabular" style={{ color: "var(--color-ink-muted)" }}>
                        {c.before ?? "None"}
                      </td>
                      <td>
                        {c.is_large_int || c.after === null ? (
                          <span className="tabular" style={{ color: "var(--color-ink-muted)" }}>
                            {c.after ?? "Removed"}
                          </span>
                        ) : (
                          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                            <input
                              type={isNumeric ? "number" : "text"}
                              step="any"
                              className={`input ${isNumeric ? "input-num" : "input-wide"}`}
                              style={{ height: 30 }}
                              value={currentVal}
                              onChange={(e) =>
                                stagePrimitive(
                                  c.pointer,
                                  label,
                                  isNumeric ? "number" : "text",
                                  e.target.value,
                                  c.after
                                )
                              }
                            />
                            {staged && (
                              <button
                                type="button"
                                className="undo-chip"
                                aria-label={`Reset ${label}`}
                                onClick={() => onUnstage(c.pointer)}
                              >
                                <RotateCcw size={11} />
                              </button>
                            )}
                            <button
                              type="button"
                              className={`pin-btn ${pinned ? "is-pinned" : ""}`}
                              aria-label={`Pin ${label}`}
                              title="Pin to Overview for this game"
                              onClick={() =>
                                togglePin({
                                  pointer: c.pointer,
                                  label,
                                  value_kind: isNumeric ? "number" : "text",
                                  raw_value: c.after ?? "",
                                })
                              }
                            >
                              <Pin size={12} />
                            </button>
                          </div>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </section>
      )}
    </div>
  );
}
