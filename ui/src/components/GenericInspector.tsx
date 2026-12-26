import { useEffect, useMemo, useState } from "react";
import {
  BookmarkPlus,
  Check,
  ChevronRight,
  Copy,
  FileJson,
  Folder,
  GitCompare,
  Globe,
  Layers,
  Pin,
  Plus,
  RotateCcw,
  Search,
  Trash2,
  TrendingDown,
  TrendingUp,
} from "lucide-react";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { compareTwoSaves, listChildren, pickSaveFile, saveGameProfile, searchSave } from "../lib/tauri";
import { ToggleSwitch } from "./ToggleSwitch";
import type {
  CompareChange,
  OpenSaveResponse,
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
  onSelectTab?: (tab: UniversalTab) => void;
  onStage: (op: PatchOp) => void;
  onUnstage: (pointer: string) => void;
  onExportJson?: () => void;
  onProfileSaved?: (savedPath: string, refreshed: OpenSaveResponse | null) => void;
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
  onSelectTab,
  onStage,
  onUnstage,
  onExportJson,
  onProfileSaved,
}: GenericInspectorProps) {
  const [internalTab, setInternalTab] = useState<UniversalTab>(
    smart && smart.highlights.length > 0 ? "overview" : "browse"
  );
  const tab = activeTab ?? internalTab;
  const switchTab = (next: UniversalTab) => {
    setInternalTab(next);
    onSelectTab?.(next);
  };

  const [pins, setPins] = useState<PinnedField[]>(() => loadPins(gameKey));

  // 2-Pane Section Explorer state
  const [pointer, setPointer] = useState("");
  const [sectionFilter, setSectionFilter] = useState("");
  const [typeFilter, setTypeFilter] = useState<"all" | "number" | "text" | "toggle">("all");
  const [nodes, setNodes] = useState<TreeNodeSummary[]>(rootChildren);
  const [rootNodes, setRootNodes] = useState<TreeNodeSummary[]>(rootChildren);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);

  // Field Finder state
  const [otherPath, setOtherPath] = useState<string | null>(null);
  const [comparing, setComparing] = useState(false);
  const [compareResults, setCompareResults] = useState<CompareChange[] | null>(null);
  const [compareError, setCompareError] = useState<string | null>(null);
  const [diffMode, setDiffMode] = useState<"all" | "up" | "down" | "numbers">("all");
  const [diffFilter, setDiffFilter] = useState("");
  const [profileName, setProfileName] = useState(gameKey);
  const [savingProfile, setSavingProfile] = useState(false);
  const [profileMsg, setProfileMsg] = useState<string | null>(null);
  const [fieldMenu, setFieldMenu] = useState<{ x: number; y: number; items: ContextMenuItem[] } | null>(
    null
  );
  const [addingField, setAddingField] = useState(false);
  const [newKey, setNewKey] = useState("");
  const [newKind, setNewKind] = useState<"number" | "text" | "toggle">("number");
  const [newVal, setNewVal] = useState("0");
  const [copiedSnippet, setCopiedSnippet] = useState<"export" | "import" | null>(null);

  useEffect(() => {
    setPins(loadPins(gameKey));
  }, [gameKey]);

  useEffect(() => {
    setPointer("");
    setHits(null);
    setQuery("");
    setSectionFilter("");
    setTypeFilter("all");
    if (rootChildren.length > 0) {
      setNodes(rootChildren);
      setRootNodes(rootChildren);
      return;
    }
    setLoading(true);
    listChildren("", 0, 500)
      .then((res) => {
        setNodes(res);
        setRootNodes(res);
      })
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
    setTypeFilter("all");
    try {
      const next = await listChildren(nextPointer, 0, 400);
      setPointer(nextPointer);
      setNodes(next);
    } finally {
      setLoading(false);
    }
  };

  const jumpToSection = async (targetPtr: string) => {
    switchTab("browse");
    await navigate(targetPtr);
  };

  const runSearch = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!query.trim()) {
      setHits(null);
      return;
    }
    setLoading(true);
    try {
      const res = await searchSave(query.trim(), 80);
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

  // Top-level sections for the 2-Pane Left Rail AND Overview quick-jump
  const topSections = useMemo(
    () => rootNodes.filter((n) => n.value_kind === "group" || n.value_kind === "list"),
    [rootNodes]
  );

  const filteredSections = useMemo(() => {
    const q = sectionFilter.trim().toLowerCase();
    if (!q) return topSections;
    return topSections.filter(
      (s) => s.label.toLowerCase().includes(q) || s.key.toLowerCase().includes(q)
    );
  }, [topSections, sectionFilter]);

  // Group smart highlights into Apple System Settings panels (never boxy spam!)
  const groupedOverview = useMemo(() => {
    const groups: Array<{ name: string; desc: string; fields: SmartField[] }> = [];
    const base = smart?.highlights ?? [];

    if (pins.length > 0) {
      groups.push({
        name: "Pinned favorites",
        desc: "Fields you pinned for quick access in this game.",
        fields: pins.map((p) => {
          const match = base.find((b) => b.pointer === p.pointer);
          return (
            match ?? {
              pointer: p.pointer,
              label: p.label,
              context: p.pointer,
              category: "Pinned",
              value_kind: p.value_kind,
              raw_value: p.raw_value,
              is_large_int: false,
              editable: true,
            }
          );
        }),
      });
    }

    const meta: Record<string, string> = {
      Resources: "Currency, funds, and stockpiled materials.",
      Stats: "Character skills, attributes, and standing.",
      Progress: "Current date, level, chapter, and milestones.",
      Identity: "Player, studio, empire, or world names.",
      Settings: "Save options and gameplay toggles.",
    };

    for (const cat of ["Resources", "Stats", "Progress", "Identity", "Settings"]) {
      const fields = base.filter((f) => f.category === cat);
      if (fields.length > 0) {
        groups.push({ name: cat, desc: meta[cat] ?? "", fields });
      }
    }
    return groups;
  }, [smart, pins]);

  // Only show Hero Summary Strip for genuine high-signal fields (Resources / Stats / Progress / Identity)
  const heroMetrics = useMemo(() => {
    const highSignal = (smart?.highlights ?? []).filter((h) => h.category !== "Settings");
    const picked = highSignal.slice(0, 3).map((h) => ({
      label: h.label,
      value: formatHeroNumber(h.raw_value, h.value_kind),
      sub: h.context ?? h.category,
    }));
    picked.push({
      label: "Format",
      value: technicalFormat,
      sub: smart ? `${smart.field_count} top values · ${smart.group_count} sections` : "Save file",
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

  useEffect(() => {
    setProfileName(gameKey);
    setProfileMsg(null);
  }, [gameKey]);

  const handleSaveDiscoveredProfile = async () => {
    const cleanName = profileName.trim() || gameKey || "Custom Game";
    const slug = cleanName
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "") || "custom-game";

    const candidateFields =
      pins.length > 0
        ? pins.map((p) => ({
            pointer: p.pointer,
            label: p.label,
            category: p.value_kind === "number" ? "Resources" : "Stats",
          }))
        : (filteredDiffs ?? []).slice(0, 12).map((c) => {
            const rawLabel = c.pointer.split("/").filter(Boolean).pop() ?? c.pointer;
            const pretty = rawLabel
              .replace(/[_-]+/g, " ")
              .replace(/\b\w/g, (ch) => ch.toUpperCase());
            return {
              pointer: c.pointer,
              label: pretty,
              category: "Resources",
            };
          });

    if (candidateFields.length === 0) return;

    setSavingProfile(true);
    setProfileMsg(null);
    try {
      const res = await saveGameProfile({
        id: slug,
        name: cleanName,
        process_names: [],
        detect_pointers: candidateFields.slice(0, 3).map((f) => f.pointer),
        title_pointer: null,
        fields: candidateFields,
      });
      setProfileMsg(`Saved reusable profile for ${cleanName} (${candidateFields.length} fields).`);
      onProfileSaved?.(res.saved_path, res.refreshed);
    } catch (e) {
      setProfileMsg(`Could not save profile: ${String(e)}`);
    } finally {
      setSavingProfile(false);
    }
  };

  const handleStageNewField = (e: React.FormEvent) => {
    e.preventDefault();
    const cleanKey = newKey.trim();
    if (!cleanKey) return;
    const escaped = cleanKey.replace(/~/g, "~0").replace(/\//g, "~1");
    const targetPtr = `${pointer}/${escaped}`;
    let parsed: unknown = newVal;
    if (newKind === "number") {
      const n = Number(newVal);
      if (Number.isNaN(n)) return;
      parsed = n;
    } else if (newKind === "toggle") {
      parsed = newVal === "true";
    }
    onStage({ op: "set", pointer: targetPtr, value: parsed, label: cleanKey });
    setNewKey("");
    setNewVal(newKind === "number" ? "0" : newKind === "toggle" ? "true" : "");
    setAddingField(false);
  };

  const openFieldContextMenu = (
    e: React.MouseEvent,
    fieldPtr: string,
    label: string,
    kind: string,
    rawVal: string | null,
    canDelete: boolean
  ) => {
    e.preventDefault();
    const pinned = isPinned(fieldPtr);
    const items: ContextMenuItem[] = [
      {
        id: "copy-val",
        label: "Copy value",
        icon: <Copy size={14} />,
        disabled: rawVal === null,
        onSelect: () => {
          if (rawVal !== null) navigator.clipboard.writeText(rawVal);
        },
      },
      {
        id: "copy-ptr",
        label: "Copy field path",
        icon: <Copy size={14} />,
        onSelect: () => navigator.clipboard.writeText(fieldPtr),
      },
      {
        id: "pin",
        label: pinned ? "Unpin from Overview" : "Pin to Overview",
        icon: <Pin size={14} />,
        onSelect: () =>
          togglePin({
            pointer: fieldPtr,
            label,
            value_kind: kind,
            raw_value: rawVal ?? "",
          }),
      },
    ];
    if (canDelete) {
      items.push({
        id: "delete-field",
        label: "Delete field",
        icon: <Trash2 size={14} />,
        danger: true,
        dividerBefore: true,
        onSelect: () => onStage({ op: "remove", pointer: fieldPtr, label }),
      });
    }
    setFieldMenu({ x: e.clientX, y: e.clientY, items });
  };

  const batchAdjustGroup = (fields: SmartField[], mult: number, floor: number) => {
    for (const f of fields) {
      if (!f.editable || f.value_kind !== "number") continue;
      const staged = pending.get(f.pointer);
      const current = staged && staged.op === "set" ? String(staged.value ?? "") : f.raw_value;
      const next = bumpNumber(current, mult, floor);
      if (next !== null) {
        stagePrimitive(f.pointer, f.label, "number", String(next), f.raw_value);
      }
    }
  };

  const copyWebSnippet = async (which: "export" | "import") => {
    const code =
      which === "export"
        ? `(()=>{const d={};for(let i=0;i<localStorage.length;i++){const k=localStorage.key(i);d[k]=localStorage.getItem(k)}const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([JSON.stringify(d,null,2)],{type:'application/json'}));a.download=(location.hostname||'web-game')+'-save.json';a.click()})()`
        : `(()=>{const i=document.createElement('input');i.type='file';i.accept='.json';i.onchange=async()=>{const d=JSON.parse(await i.files[0].text());for(const[k,v]of Object.entries(d))localStorage.setItem(k,String(v));location.reload()};i.click()})()`;
    await navigator.clipboard.writeText(code);
    setCopiedSnippet(which);
    window.setTimeout(() => setCopiedSnippet(null), 2000);
  };

  const stagedNewInSection = useMemo(() => {
    if (hits) return [];
    const existing = new Set(nodes.map((n) => n.pointer));
    const prefix = pointer ? `${pointer}/` : "/";
    const list: Array<{ pointer: string; label: string; value: unknown }> = [];
    for (const [ptr, op] of pending.entries()) {
      if (op.op !== "set" || existing.has(ptr)) continue;
      if (!ptr.startsWith(prefix)) continue;
      const rest = ptr.slice(prefix.length);
      if (!rest || rest.includes("/")) continue;
      list.push({ pointer: ptr, label: op.label ?? rest, value: op.value });
    }
    return list;
  }, [pending, nodes, pointer, hits]);

  const segments = pointer ? pointer.slice(1).split("/") : [];

  const rows = useMemo(() => {
    const rawRows = hits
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

    if (typeFilter === "all") return rawRows;
    return rawRows.filter((r) => r.kind === typeFilter);
  }, [hits, nodes, typeFilter]);

  const activeTopSection = pointer ? "/" + pointer.slice(1).split("/")[0] : "";

  return (
    <div
      className={tab === "browse" ? "canvas-wide animate-panel" : "canvas-inner animate-panel"}
    >
      {showInternalTabs && (
        <nav className="subtabs" aria-label="Universal tools">
          <button
            type="button"
            className={`subtab ${tab === "overview" ? "is-active" : ""}`}
            onClick={() => switchTab("overview")}
          >
            Overview
          </button>
          <button
            type="button"
            className={`subtab ${tab === "browse" ? "is-active" : ""}`}
            onClick={() => switchTab("browse")}
          >
            All fields
          </button>
          <button
            type="button"
            className={`subtab ${tab === "finder" ? "is-active" : ""}`}
            onClick={() => switchTab("finder")}
          >
            Field Finder
          </button>
        </nav>
      )}

      {/* TAB 1: CALM APPLE SYSTEM SETTINGS OVERVIEW (ZERO CARD SPAM) */}
      {tab === "overview" && (
        <div className="animate-panel" style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          {heroMetrics.length >= 2 && (
            <div
              className="summary-strip"
              style={{
                gridTemplateColumns: `repeat(${heroMetrics.length}, minmax(0, 1fr))`,
              }}
              aria-label="Save highlights"
            >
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
          )}

          {groupedOverview.map((group) => {
            const numericCount = group.fields.filter(
              (f) => f.editable && f.value_kind === "number"
            ).length;
            return (
            <section className="panel" key={group.name}>
              <div className="panel-head">
                <div>
                  <h2 className="panel-title">{group.name}</h2>
                  {group.desc && <p className="panel-desc">{group.desc}</p>}
                </div>
                {numericCount >= 2 && (group.name === "Resources" || group.name === "Stats") && (
                  <div style={{ display: "flex", gap: 8 }}>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => batchAdjustGroup(group.fields, 1.1, 1)}
                    >
                      +10% all
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => batchAdjustGroup(group.fields, 2.0, 10)}
                    >
                      ×2 all
                    </button>
                  </div>
                )}
              </div>
              <div className="row-list">
                {group.fields.map((field) => {
                  const staged = pending.get(field.pointer);
                  const isRemoved = staged?.op === "remove";
                  const val =
                    staged && staged.op === "set" ? String(staged.value ?? "") : field.raw_value;
                  const pinned = isPinned(field.pointer);
                  return (
                    <div
                      className={`field-row ${staged ? "is-modified-row" : ""}`}
                      key={field.pointer}
                      onContextMenu={(e) =>
                        openFieldContextMenu(
                          e,
                          field.pointer,
                          field.label,
                          field.value_kind,
                          val,
                          field.editable
                        )
                      }
                      title="Right-click for copy, pin, or delete field"
                    >
                      <div>
                        <div className="field-label">{field.label}</div>
                        <div className="field-sub">
                          {field.context ?? field.pointer}
                        </div>
                      </div>
                      <div className="field-controls">
                        {isRemoved ? (
                          <>
                            <span className="diff-pill is-danger">Deleted</span>
                            <button
                              type="button"
                              className="undo-chip"
                              aria-label={`Undo delete ${field.label}`}
                              onClick={() => onUnstage(field.pointer)}
                            >
                              <RotateCcw size={11} />
                            </button>
                          </>
                        ) : (
                          <>
                        {field.editable && field.value_kind === "number" && (
                          <div className="row-hover-tools">
                            {[
                              { label: "+10%", mult: 1.1, floor: 1 },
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

                        {staged && (
                          <>
                            <span className="diff-pill">Edited</span>
                            <button
                              type="button"
                              className="undo-chip"
                              aria-label={`Reset ${field.label}`}
                              title={`Reset to ${field.raw_value}`}
                              onClick={() => onUnstage(field.pointer)}
                            >
                              <RotateCcw size={11} />
                            </button>
                          </>
                        )}

                        {!field.editable ? (
                          <span className="tabular" style={{ fontWeight: 500 }}>
                            {field.raw_value}
                          </span>
                        ) : field.value_kind === "toggle" ? (
                          <div className="toggle-row">
                            <ToggleSwitch
                              checked={val === "true"}
                              label={field.label}
                              onChange={(next) =>
                                stagePrimitive(
                                  field.pointer,
                                  field.label,
                                  "toggle",
                                  String(next),
                                  field.raw_value
                                )
                              }
                            />
                            <span className="toggle-state-text">
                              {val === "true" ? "On" : "Off"}
                            </span>
                          </div>
                        ) : (
                          <input
                            type={field.value_kind === "number" ? "number" : "text"}
                            step="any"
                            aria-label={field.label}
                            className={`input ${field.value_kind === "number" ? "input-num" : "input-wide"}`}
                            style={{ width: field.value_kind === "number" ? 148 : 220 }}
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

                        <button
                          type="button"
                          className={`pin-btn ${pinned ? "is-pinned" : ""}`}
                          aria-label={pinned ? `Unpin ${field.label}` : `Pin ${field.label}`}
                          title={pinned ? "Unpin" : "Pin to favorites"}
                          onClick={() =>
                            togglePin({
                              pointer: field.pointer,
                              label: field.label,
                              value_kind: field.value_kind,
                              raw_value: field.raw_value,
                            })
                          }
                        >
                          <Pin size={13} />
                        </button>
                          </>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </section>
            );
          })}

          {/* Direct Jump to Save Sections & Field Finder */}
          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">
                  Explore save sections ({topSections.length})
                </h2>
                <p className="panel-desc">
                  Jump directly into any section of this file, or use Field Finder to isolate hidden stats in seconds.
                </p>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => switchTab("finder")}
                >
                  <GitCompare size={13} />
                  <span>Field Finder</span>
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => switchTab("browse")}
                >
                  <Layers size={13} />
                  <span>Browse all</span>
                </button>
              </div>
            </div>
            {topSections.length > 0 && (
              <div className="panel-body">
                <div className="section-jump-grid">
                  {topSections.slice(0, 12).map((sec) => (
                    <button
                      key={sec.pointer}
                      type="button"
                      className="section-jump-btn"
                      onClick={() => jumpToSection(sec.pointer)}
                    >
                      <span className="section-jump-left">
                        <Folder size={14} style={{ color: "var(--color-accent)", flexShrink: 0 }} />
                        <span className="section-jump-name">{sec.label}</span>
                      </span>
                      <span className="game-count">{sec.preview}</span>
                    </button>
                  ))}
                </div>
              </div>
            )}
          </section>
        </div>
      )}

      {/* TAB 2: 2-PANE APPLE FINDER / CLARIS MASTER-DETAIL EXPLORER */}
      {tab === "browse" && (
        <div className="explorer-split animate-panel">
          {/* Left Rail: Searchable Sections */}
          <aside className="explorer-rail" aria-label="Save sections">
            <div className="explorer-rail-head">
              <div className="explorer-rail-title">
                Sections ({topSections.length})
              </div>
              <input
                type="search"
                className="input"
                style={{ width: "100%", height: 32, fontSize: 12.5 }}
                placeholder="Filter sections…"
                value={sectionFilter}
                onChange={(e) => setSectionFilter(e.target.value)}
              />
            </div>

            <div className="explorer-rail-list">
              <button
                type="button"
                className={`explorer-rail-item ${pointer === "" && !hits ? "is-active" : ""}`}
                onClick={() => navigate("")}
              >
                <span className="explorer-rail-name">Top-level values</span>
                <span className="game-count">{rootNodes.length}</span>
              </button>

              {filteredSections.map((sec) => {
                const isSelected = !hits && (pointer === sec.pointer || activeTopSection === sec.pointer);
                return (
                  <button
                    key={sec.pointer}
                    type="button"
                    className={`explorer-rail-item ${isSelected ? "is-active" : ""}`}
                    onClick={() => navigate(sec.pointer)}
                    title={sec.pointer}
                  >
                    <span className="explorer-rail-name">{sec.label}</span>
                    <span className="game-count">{sec.child_count ?? ""}</span>
                  </button>
                );
              })}
            </div>
          </aside>

          {/* Right Pane: Crisp Field Inspector */}
          <section className="panel explorer-main">
            <div className="panel-head">
              <div style={{ minWidth: 0 }}>
                <div className="breadcrumb-row">
                  <button
                    type="button"
                    className="btn btn-quiet btn-sm"
                    onClick={() => navigate("")}
                  >
                    Top
                  </button>
                  {segments.map((seg, idx) => {
                    const target = "/" + segments.slice(0, idx + 1).join("/");
                    return (
                      <span
                        key={target}
                        style={{ display: "inline-flex", alignItems: "center", gap: 4 }}
                      >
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
              </div>

              <form onSubmit={runSearch} style={{ display: "flex", gap: 8, flexShrink: 0 }}>
                <input
                  type="search"
                  className="input"
                  style={{ width: 196, height: 32 }}
                  placeholder="Search whole save…"
                  value={query}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    if (!e.target.value.trim()) setHits(null);
                  }}
                />
                <button type="submit" className="btn btn-sm">
                  <Search size={13} />
                  <span>Search</span>
                </button>
                {onExportJson && (
                  <button
                    type="button"
                    className="btn btn-sm"
                    title="Copy decoded save as readable JSON"
                    onClick={onExportJson}
                  >
                    <FileJson size={13} />
                    <span>JSON</span>
                  </button>
                )}
              </form>
            </div>

            <div className="explorer-toolbar">
              <div className="filter-strip">
                {(
                  [
                    ["all", "All"],
                    ["number", "Numbers"],
                    ["text", "Text"],
                    ["toggle", "Toggles"],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    className={`chip ${typeFilter === id ? "is-selected" : ""}`}
                    onClick={() => setTypeFilter(id)}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                {!hits && (
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => setAddingField((prev) => !prev)}
                  >
                    <Plus size={13} />
                    <span>Add field</span>
                  </button>
                )}
                <span style={{ fontSize: 12, color: "var(--color-ink-muted)" }}>
                  {hits ? `${rows.length} search matches` : `${rows.length} items`}
                </span>
              </div>
            </div>

            {addingField && !hits && (
              <form className="add-field-bar" onSubmit={handleStageNewField}>
                <input
                  type="text"
                  className="input"
                  style={{ height: 32, flex: 1, minWidth: 140 }}
                  placeholder="New field key (e.g. BonusGold)"
                  value={newKey}
                  onChange={(e) => setNewKey(e.target.value)}
                  required
                />
                <select
                  className="input"
                  style={{ height: 32, width: 112 }}
                  value={newKind}
                  onChange={(e) => {
                    const next = e.target.value as "number" | "text" | "toggle";
                    setNewKind(next);
                    setNewVal(next === "number" ? "0" : next === "toggle" ? "true" : "");
                  }}
                >
                  <option value="number">Number</option>
                  <option value="text">Text</option>
                  <option value="toggle">Toggle</option>
                </select>
                {newKind === "toggle" ? (
                  <select
                    className="input"
                    style={{ height: 32, width: 96 }}
                    value={newVal}
                    onChange={(e) => setNewVal(e.target.value)}
                  >
                    <option value="true">On</option>
                    <option value="false">Off</option>
                  </select>
                ) : (
                  <input
                    type={newKind === "number" ? "number" : "text"}
                    step="any"
                    className="input"
                    style={{ height: 32, width: 140 }}
                    placeholder="Value"
                    value={newVal}
                    onChange={(e) => setNewVal(e.target.value)}
                  />
                )}
                <button type="submit" className="btn btn-sm">
                  Stage add
                </button>
              </form>
            )}

            {loading ? (
              <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
                Loading fields…
              </div>
            ) : rows.length === 0 && stagedNewInSection.length === 0 ? (
              <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
                {hits ? "Nothing matched that search." : "No matching fields in this section."}
              </div>
            ) : (
              <div className="row-list explorer-rows">
                {stagedNewInSection.map((item) => (
                  <div className="field-row is-modified-row" key={item.pointer}>
                    <div style={{ minWidth: 0 }}>
                      <div className="field-label">{item.label}</div>
                      <div className="field-sub mono" style={{ fontSize: 11.5 }}>
                        {item.pointer}
                      </div>
                    </div>
                    <div className="field-controls">
                      <span className="diff-pill">New</span>
                      <span className="mono" style={{ fontSize: 12.5 }}>
                        {String(item.value ?? "")}
                      </span>
                      <button
                        type="button"
                        className="undo-chip"
                        aria-label={`Remove new field ${item.label}`}
                        onClick={() => onUnstage(item.pointer)}
                      >
                        <RotateCcw size={11} />
                      </button>
                    </div>
                  </div>
                ))}
                {rows.map((r) => {
                  const staged = pending.get(r.pointer);
                  const isRemoved = staged?.op === "remove";
                  const val =
                    staged && staged.op === "set" ? String(staged.value ?? "") : (r.rawValue ?? "");
                  const pinned = isPinned(r.pointer);
                  return (
                    <div
                      className={`field-row ${staged ? "is-modified-row" : ""}`}
                      key={r.pointer}
                      onContextMenu={(e) =>
                        openFieldContextMenu(
                          e,
                          r.pointer,
                          r.label,
                          r.kind,
                          val,
                          r.editable && !r.isLargeInt
                        )
                      }
                      title="Right-click for copy, pin, or delete field"
                    >
                      <div style={{ minWidth: 0 }}>
                        <div className="field-label">{r.label}</div>
                        <div className="field-sub mono" style={{ fontSize: 11.5 }}>
                          {hits ? r.pointer : r.kind}
                        </div>
                      </div>

                      <div className="field-controls">
                        {isRemoved ? (
                          <>
                            <span className="diff-pill is-danger">Deleted</span>
                            <button
                              type="button"
                              className="undo-chip"
                              aria-label={`Undo delete ${r.label}`}
                              onClick={() => onUnstage(r.pointer)}
                            >
                              <RotateCcw size={11} />
                            </button>
                          </>
                        ) : r.kind === "group" || r.kind === "list" ? (
                          <button
                            type="button"
                            className="btn btn-sm"
                            onClick={() => navigate(r.pointer)}
                          >
                            <span>{r.preview}</span>
                            <ChevronRight size={14} />
                          </button>
                        ) : r.isLargeInt ? (
                          <span
                            className="mono"
                            style={{ fontSize: 12.5, color: "var(--color-ink-muted)" }}
                          >
                            {r.rawValue} (protected ID)
                          </span>
                        ) : r.kind === "toggle" ? (
                          <>
                            <ToggleSwitch
                              checked={val === "true"}
                              label={r.label}
                              onChange={(next) =>
                                stagePrimitive(r.pointer, r.label, "toggle", String(next), r.rawValue)
                              }
                            />
                            <span className="toggle-state-text">
                              {val === "true" ? "On" : "Off"}
                            </span>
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
                          </>
                        ) : (
                          <>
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
                            <input
                              type={r.kind === "number" ? "number" : "text"}
                              step="any"
                              className={`input ${r.kind === "number" ? "input-num" : "input-wide"}`}
                              style={{ height: 32 }}
                              value={val}
                              onChange={(e) =>
                                stagePrimitive(r.pointer, r.label, r.kind, e.target.value, r.rawValue)
                              }
                            />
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
                          </>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        </div>
      )}

      {/* TAB 3: GUIDED FIELD FINDER */}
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

          {(pins.length > 0 || (filteredDiffs && filteredDiffs.length > 0)) && (
            <div className="explorer-toolbar" style={{ borderTop: "1px solid var(--color-border-subtle)" }}>
              <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                <span style={{ fontSize: 12.5, fontWeight: 500 }}>Save as permanent game profile:</span>
                <input
                  type="text"
                  className="input"
                  style={{ height: 30, width: 190 }}
                  value={profileName}
                  onChange={(e) => setProfileName(e.target.value)}
                  placeholder="Game name"
                />
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  disabled={savingProfile}
                  onClick={handleSaveDiscoveredProfile}
                >
                  <BookmarkPlus size={13} />
                  <span>
                    {savingProfile
                      ? "Saving…"
                      : pins.length > 0
                        ? `Save profile (${pins.length} pinned)`
                        : `Save profile (${Math.min(filteredDiffs?.length ?? 0, 12)} found)`}
                  </span>
                </button>
              </div>
              {profileMsg && (
                <span style={{ fontSize: 12.5, color: "var(--color-accent)" }}>{profileMsg}</span>
              )}
            </div>
          )}

          {compareResults !== null && (
            <div className="explorer-toolbar">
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

      {tab === "finder" && (
        <section className="panel animate-panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Browser & itch.io HTML5 games</h2>
              <p className="panel-desc">
                For HTML5 games stored in browser localStorage, copy the export snippet into your browser console (F12), edit the downloaded JSON in Savewell, then re-import it.
              </p>
            </div>
            <div style={{ display: "flex", gap: 8, flexShrink: 0 }}>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => copyWebSnippet("export")}
              >
                {copiedSnippet === "export" ? <Check size={13} /> : <Globe size={13} />}
                <span>{copiedSnippet === "export" ? "Copied export" : "Copy export snippet"}</span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => copyWebSnippet("import")}
              >
                {copiedSnippet === "import" ? <Check size={13} /> : <Copy size={13} />}
                <span>{copiedSnippet === "import" ? "Copied import" : "Copy import snippet"}</span>
              </button>
            </div>
          </div>
        </section>
      )}

      {fieldMenu && (
        <ContextMenu
          x={fieldMenu.x}
          y={fieldMenu.y}
          items={fieldMenu.items}
          onClose={() => setFieldMenu(null)}
        />
      )}
    </div>
  );
}
