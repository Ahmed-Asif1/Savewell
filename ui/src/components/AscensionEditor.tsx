import { useMemo, useState } from "react";
import { FileUp, Minus, Plus, RotateCcw, SlidersHorizontal, Trash2 } from "lucide-react";
import type { AscensionView, PatchOp, RootAffinityView } from "../types/save";

interface AscensionEditorProps {
  view: AscensionView;
  pending: Map<string, PatchOp>;
  onStage: (op: PatchOp) => void;
  onUnstage: (pointer: string) => void;
  onImportRecipe: () => void;
}

type Section = "attributes" | "cultivation" | "roots" | "daos" | "inventory";

function effectiveValue<T>(
  pending: Map<string, PatchOp>,
  pointer: string,
  original: T
): T {
  const op = pending.get(pointer);
  if (op && op.op === "set" && op.value !== undefined) {
    return op.value as T;
  }
  return original;
}

function formatCompact(n: number): string {
  if (Math.abs(n) >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (Math.abs(n) >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (Math.abs(n) >= 10_000) return `${(n / 1_000).toFixed(1)}K`;
  if (Number.isInteger(n)) return n.toLocaleString();
  return Number(n.toFixed(1)).toLocaleString();
}

function clampPct(n: number): number {
  return Math.max(0, Math.min(100, n));
}

function sliderStyle(value: number, min: number, max: number): React.CSSProperties {
  const pct = max > min ? clampPct(((value - min) / (max - min)) * 100) : 0;
  return { ["--pct" as string]: `${pct}%` };
}

export function AscensionEditor({
  view,
  pending,
  onStage,
  onUnstage,
  onImportRecipe,
}: AscensionEditorProps) {
  const [section, setSection] = useState<Section>("attributes");
  const [newDao, setNewDao] = useState(view.catalogs.daos[0] ?? "Sword");
  const [daoFilter, setDaoFilter] = useState("");
  const [newProf, setNewProf] = useState(view.catalogs.professions[0] ?? "Alchemy");
  const [invQuery, setInvQuery] = useState("");

  const base = view.player_pointer;

  const stageOrClear = (
    pointer: string,
    value: unknown,
    original: unknown,
    label: string
  ) => {
    if (JSON.stringify(value) === JSON.stringify(original)) {
      onUnstage(pointer);
    } else {
      onStage({ op: "set", pointer, value, label });
    }
  };

  const realmInfo = useMemo(
    () =>
      view.catalogs.realms.find((r) => r.id === view.cultivation.realm) ??
      view.catalogs.realms[0],
    [view.catalogs.realms, view.cultivation.realm]
  );

  const attrDefs: Array<{
    key: keyof AscensionView["attributes"];
    jsonKey: string;
    label: string;
    desc: string;
  }> = [
    { key: "strength", jsonKey: "Strength", label: "Strength", desc: "Physical strike and body power" },
    { key: "agility", jsonKey: "Agility", label: "Agility", desc: "Speed, evasion, and initiative" },
    { key: "constitution", jsonKey: "Constitution", label: "Constitution", desc: "Vitality, endurance, and resilience" },
    { key: "spirit", jsonKey: "Spirit", label: "Spirit", desc: "Qi pool, sense, and spiritual arts" },
    { key: "comprehension", jsonKey: "Comprehension", label: "Comprehension", desc: "Cultivation speed and Dao insight" },
    { key: "luck", jsonKey: "Luck", label: "Luck", desc: "Fortuitous encounters and favorable rolls" },
    { key: "charm", jsonKey: "Charm", label: "Charm", desc: "Presence, diplomacy, and relationships" },
  ];

  const applyGentleBoost = (delta: number) => {
    for (const a of attrDefs) {
      const ptr = `${base}/Attributes/${a.jsonKey}`;
      const orig = view.attributes[a.key];
      stageOrClear(ptr, orig + delta, orig, a.label);
    }
  };

  const currentQi = effectiveValue(pending, `${base}/Cultivation/Qi`, view.cultivation.qi);
  const currentFoundation = effectiveValue(
    pending,
    `${base}/Cultivation/Foundation`,
    view.cultivation.foundation
  );
  const currentStones = effectiveValue(pending, `${base}/SpiritStones`, view.spirit_stones);
  const currentRealm = effectiveValue(
    pending,
    `${base}/Cultivation/Realm`,
    view.cultivation.realm
  );
  const currentStage = effectiveValue(
    pending,
    `${base}/Cultivation/Stage`,
    view.cultivation.stage
  );
  const currentDaoHeart = effectiveValue(pending, `${base}/DaoHeart`, view.dao_heart);
  const currentBloodline = effectiveValue(
    pending,
    `${base}/BloodlinePurity`,
    view.bloodline_purity
  );
  const currentKarma = effectiveValue(pending, `${base}/Karma`, view.karma);
  const currentFame = effectiveValue(pending, `${base}/Fame`, view.fame);
  const currentLifespan = effectiveValue(pending, `${base}/BonusLifespan`, view.bonus_lifespan);
  const currentPhysique = effectiveValue(pending, `${base}/PhysiqueId`, view.physique_id);
  const currentFate = effectiveValue(pending, `${base}/Fate`, view.fate);
  const currentDifficulty = effectiveValue(pending, `${base}/Difficulty`, view.difficulty);

  const currentTraits = effectiveValue<string[]>(pending, `${base}/Traits`, view.traits);

  const currentAffinities = effectiveValue<RootAffinityView[]>(
    pending,
    `${base}/Root/Affinities`,
    view.root_affinities
  ).map((a) => ({
    element: a.element ?? (a as unknown as { Element?: string }).Element ?? "Metal",
    purity: a.purity ?? (a as unknown as { Purity?: number }).Purity ?? 50,
  }));

  const updateAffinities = (next: RootAffinityView[]) => {
    const serialized = next.map((a) => ({ Element: a.element, Purity: a.purity }));
    const origSerialized = view.root_affinities.map((a) => ({
      Element: a.element,
      Purity: a.purity,
    }));
    stageOrClear(
      `${base}/Root/Affinities`,
      serialized,
      origSerialized,
      "Spiritual Root Affinities"
    );
  };

  const toggleTrait = (trait: string) => {
    const exists = currentTraits.includes(trait);
    const next = exists
      ? currentTraits.filter((t) => t !== trait)
      : [...currentTraits, trait];
    stageOrClear(`${base}/Traits`, next, view.traits, "Character Traits");
  };

  const displayedDaos = useMemo(() => {
    const map = new Map<string, { original: number; current: number }>();
    for (const d of view.daos) {
      map.set(d.name, { original: d.level, current: d.level });
    }
    const prefix = `${base}/Dao/`;
    for (const [ptr, op] of pending.entries()) {
      if (ptr.startsWith(prefix) && op.op === "set") {
        const name = ptr.slice(prefix.length);
        const existing = map.get(name);
        map.set(name, {
          original: existing?.original ?? 0,
          current: Number(op.value ?? 0),
        });
      }
    }
    const q = daoFilter.trim().toLowerCase();
    return Array.from(map.entries())
      .filter(([name]) => !q || name.toLowerCase().includes(q))
      .sort((a, b) => b[1].current - a[1].current || a[0].localeCompare(b[0]));
  }, [view.daos, pending, base, daoFilter]);

  const displayedProfs = useMemo(() => {
    const map = new Map<string, { originalLevel: number; currentLevel: number; tier: number }>();
    for (const p of view.professions) {
      map.set(p.name, {
        originalLevel: p.level,
        currentLevel: effectiveValue(pending, `${base}/Professions/${p.name}/Level`, p.level),
        tier: effectiveValue(pending, `${base}/Professions/${p.name}/UnionTier`, p.union_tier),
      });
    }
    const prefix = `${base}/Professions/`;
    for (const [ptr, op] of pending.entries()) {
      if (ptr.startsWith(prefix) && ptr.endsWith("/Level") && op.op === "set") {
        const name = ptr.slice(prefix.length, ptr.length - "/Level".length);
        if (!map.has(name)) {
          map.set(name, {
            originalLevel: 0,
            currentLevel: Number(op.value ?? 0),
            tier: 0,
          });
        }
      }
    }
    return Array.from(map.entries()).sort((a, b) => b[1].currentLevel - a[1].currentLevel);
  }, [view.professions, pending, base]);

  const filteredInventory = useMemo(() => {
    const q = invQuery.trim().toLowerCase();
    if (!q) return view.inventory;
    return view.inventory.filter(
      (i) => i.name.toLowerCase().includes(q) || i.kind.toLowerCase().includes(q)
    );
  }, [view.inventory, invQuery]);

  const stoneSteps =
    currentStones >= 1_000_000
      ? [
          { label: "+1M", delta: 1_000_000 },
          { label: "+10M", delta: 10_000_000 },
        ]
      : [
          { label: "+10K", delta: 10_000 },
          { label: "+50K", delta: 50_000 },
        ];

  const stageCap = realmInfo
    ? Math.round(realmInfo.stage_base_qi * Math.pow(1.3, Math.max(0, currentStage - 1)))
    : 100;
  const qiScale = clampPct((currentQi / Math.max(1, stageCap)) * 100) / 100;
  const daoHeartScale = clampPct(currentDaoHeart) / 100;

  return (
    <div className="canvas-inner animate-panel">
      {/* Calm 4-tile Hero Summary Strip with staggered spring entrance and scaleX meters */}
      <div className="summary-strip" aria-label="Character summary">
        <div className="summary-cell" style={{ ["--stagger" as string]: 0 }}>
          <div className="summary-label">Current realm</div>
          <div className="summary-value">{realmInfo?.label ?? currentRealm}</div>
          <div className="summary-sub">
            Stage {currentStage} of {realmInfo?.stages ?? 4}
          </div>
        </div>
        <div className="summary-cell" style={{ ["--stagger" as string]: 1 }}>
          <div className="summary-label">Qi gathered</div>
          <div className="summary-value" title={currentQi.toLocaleString()}>
            {formatCompact(currentQi)}
          </div>
          <div className="meter-track" aria-hidden="true">
            <div className="meter-fill" style={{ transform: `scaleX(${qiScale})` }} />
          </div>
        </div>
        <div className="summary-cell" style={{ ["--stagger" as string]: 2 }}>
          <div className="summary-label">Spirit stones</div>
          <div className="summary-value" title={currentStones.toLocaleString()}>
            {formatCompact(currentStones)}
          </div>
          <div className="summary-sub">{currentStones.toLocaleString()} total</div>
        </div>
        <div className="summary-cell" style={{ ["--stagger" as string]: 3 }}>
          <div className="summary-label">Dao heart</div>
          <div className="summary-value">{currentDaoHeart.toFixed(1)}</div>
          <div className="meter-track" aria-hidden="true">
            <div className="meter-fill" style={{ transform: `scaleX(${daoHeartScale})` }} />
          </div>
        </div>
      </div>

      {/* Quick Safe Recipes Strip */}
      <div className="recipe-bar" aria-label="Quick recipes">
        <div className="recipe-bar-left">
          <SlidersHorizontal size={14} style={{ color: "var(--color-accent)" }} />
          <span className="recipe-title">Quick recipes</span>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => applyGentleBoost(5)}
          >
            Gentle +5 all
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => applyGentleBoost(10)}
          >
            Balanced +10 all
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() =>
              stageOrClear(`${base}/DaoHeart`, Math.max(85, currentDaoHeart), view.dao_heart, "Dao Heart")
            }
          >
            Steady Dao heart (85)
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() =>
              stageOrClear(
                `${base}/Cultivation/Qi`,
                Math.round(stageCap * 0.9),
                view.cultivation.qi,
                "Qi Gathered"
              )
            }
          >
            Fill stage Qi (90%)
          </button>
        </div>
        <button type="button" className="btn btn-quiet btn-sm" onClick={onImportRecipe}>
          <FileUp size={13} />
          <span>Import recipe…</span>
        </button>
      </div>

      {/* Section Sub-tabs */}
      <nav className="subtabs" aria-label="Character sections">
        {(
          [
            ["attributes", "Attributes"],
            ["cultivation", "Qi and resources"],
            ["roots", "Roots and traits"],
            ["daos", `Dao and crafts (${displayedDaos.length})`],
            ["inventory", `Bag (${view.inventory.length})`],
          ] as Array<[Section, string]>
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            className={`subtab ${section === id ? "is-active" : ""}`}
            onClick={() => setSection(id)}
          >
            {label}
          </button>
        ))}
      </nav>

      {/* SECTION: ATTRIBUTES */}
      {section === "attributes" && (
        <div className="animate-panel" style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Core attributes</h2>
                <p className="panel-desc">
                  Drag any slider or adjust gently. Most peak cultivators sit between 90 and 150.
                </p>
              </div>
            </div>
            <div className="row-list">
              {attrDefs.map((a) => {
                const ptr = `${base}/Attributes/${a.jsonKey}`;
                const orig = view.attributes[a.key];
                const cur = effectiveValue(pending, ptr, orig);
                const diff = cur - orig;
                const maxSlider = Math.max(180, orig + 40, cur);
                return (
                  <div className="field-row" key={a.key}>
                    <div>
                      <div className="field-label">{a.label}</div>
                      <div className="field-sub">{a.desc}</div>
                    </div>
                    <div className="field-controls">
                      {diff !== 0 && (
                        <>
                          <span className="diff-pill">
                            {diff > 0 ? `+${diff}` : diff}
                          </span>
                          <button
                            type="button"
                            className="undo-chip"
                            title={`Reset ${a.label} to ${orig}`}
                            aria-label={`Reset ${a.label}`}
                            onClick={() => onUnstage(ptr)}
                          >
                            <RotateCcw size={12} />
                          </button>
                        </>
                      )}
                      <input
                        type="range"
                        className="slider"
                        style={sliderStyle(cur, 1, maxSlider)}
                        aria-label={`${a.label} slider`}
                        min={1}
                        max={maxSlider}
                        value={cur}
                        onChange={(e) => {
                          const v = parseInt(e.target.value, 10);
                          if (!Number.isNaN(v)) stageOrClear(ptr, v, orig, a.label);
                        }}
                      />
                      <div className="stepper">
                        <button
                          type="button"
                          className="stepper-btn"
                          aria-label={`Decrease ${a.label}`}
                          onClick={() => stageOrClear(ptr, Math.max(1, cur - 1), orig, a.label)}
                        >
                          <Minus size={13} />
                        </button>
                        <input
                          type="number"
                          className="stepper-input"
                          aria-label={a.label}
                          value={cur}
                          min={1}
                          max={9999}
                          onChange={(e) => {
                            const v = parseInt(e.target.value, 10);
                            if (!Number.isNaN(v)) stageOrClear(ptr, v, orig, a.label);
                          }}
                        />
                        <button
                          type="button"
                          className="stepper-btn"
                          aria-label={`Increase ${a.label}`}
                          onClick={() => stageOrClear(ptr, cur + 1, orig, a.label)}
                        >
                          <Plus size={13} />
                        </button>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          </section>

          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Identity and standing</h2>
                <p className="panel-desc">Physique, bloodline, mind, and reputation.</p>
              </div>
            </div>
            <div className="row-list">
              <div className="field-row">
                <div>
                  <div className="field-label">Physique</div>
                  <div className="field-sub">Innate body constitution</div>
                </div>
                <div className="field-controls">
                  <select
                    className="select input-wide"
                    value={currentPhysique}
                    onChange={(e) =>
                      stageOrClear(`${base}/PhysiqueId`, e.target.value, view.physique_id, "Physique")
                    }
                  >
                    {!view.catalogs.physiques.includes(currentPhysique) && (
                      <option value={currentPhysique}>{currentPhysique}</option>
                    )}
                    {view.catalogs.physiques.map((p) => (
                      <option key={p} value={p}>
                        {p.replace(/_/g, " ")}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="field-row">
                <div>
                  <div className="field-label">Dao heart</div>
                  <div className="field-sub">Mental clarity and steadiness (0 to 100)</div>
                </div>
                <div className="field-controls">
                  {currentDaoHeart !== view.dao_heart && (
                    <>
                      <span className="diff-pill">
                        {view.dao_heart.toFixed(1)} → {currentDaoHeart.toFixed(1)}
                      </span>
                      <button
                        type="button"
                        className="undo-chip"
                        aria-label="Reset Dao heart"
                        onClick={() => onUnstage(`${base}/DaoHeart`)}
                      >
                        <RotateCcw size={12} />
                      </button>
                    </>
                  )}
                  <input
                    type="range"
                    className="slider"
                    style={sliderStyle(currentDaoHeart, 0, 100)}
                    aria-label="Dao heart slider"
                    min={0}
                    max={100}
                    step={0.5}
                    value={currentDaoHeart}
                    onChange={(e) => {
                      const v = parseFloat(e.target.value);
                      if (!Number.isNaN(v)) stageOrClear(`${base}/DaoHeart`, v, view.dao_heart, "Dao Heart");
                    }}
                  />
                  <input
                    type="number"
                    step="0.5"
                    className="input input-num"
                    value={Number(currentDaoHeart.toFixed(1))}
                    onChange={(e) => {
                      const v = parseFloat(e.target.value);
                      if (!Number.isNaN(v)) stageOrClear(`${base}/DaoHeart`, v, view.dao_heart, "Dao Heart");
                    }}
                  />
                </div>
              </div>

              <div className="field-row">
                <div>
                  <div className="field-label">Bloodline purity</div>
                  <div className="field-sub">Percentage from 0 to 100</div>
                </div>
                <div className="field-controls">
                  <input
                    type="range"
                    className="slider"
                    style={sliderStyle(currentBloodline, 0, 100)}
                    aria-label="Bloodline purity slider"
                    min={0}
                    max={100}
                    step={1}
                    value={currentBloodline}
                    onChange={(e) => {
                      const v = parseFloat(e.target.value);
                      if (!Number.isNaN(v)) {
                        stageOrClear(`${base}/BloodlinePurity`, v, view.bloodline_purity, "Bloodline Purity");
                      }
                    }}
                  />
                  <input
                    type="number"
                    step="0.5"
                    className="input input-num"
                    value={Number(currentBloodline.toFixed(1))}
                    onChange={(e) => {
                      const v = parseFloat(e.target.value);
                      if (!Number.isNaN(v)) {
                        stageOrClear(`${base}/BloodlinePurity`, v, view.bloodline_purity, "Bloodline Purity");
                      }
                    }}
                  />
                </div>
              </div>

              <div className="field-row">
                <div>
                  <div className="field-label">Fate</div>
                  <div className="field-sub">Destined path</div>
                </div>
                <div className="field-controls">
                  <select
                    className="select input-wide"
                    value={currentFate}
                    onChange={(e) => stageOrClear(`${base}/Fate`, e.target.value, view.fate, "Fate")}
                  >
                    {view.catalogs.fates.map((f) => (
                      <option key={f} value={f}>
                        {f}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="field-row">
                <div>
                  <div className="field-label">Difficulty</div>
                  <div className="field-sub">World simulation mode</div>
                </div>
                <div className="field-controls">
                  <select
                    className="select input-wide"
                    value={currentDifficulty}
                    onChange={(e) =>
                      stageOrClear(`${base}/Difficulty`, e.target.value, view.difficulty, "Difficulty")
                    }
                  >
                    {view.catalogs.difficulties.map((d) => (
                      <option key={d} value={d}>
                        {d}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="field-row">
                <div>
                  <div className="field-label">Karma, Fame, and Bonus lifespan</div>
                  <div className="field-sub">Fine-tune reputation or extra years</div>
                </div>
                <div className="field-controls">
                  <input
                    type="number"
                    className="input input-num"
                    title="Karma"
                    aria-label="Karma"
                    value={Number(currentKarma.toFixed(1))}
                    onChange={(e) => {
                      const v = parseFloat(e.target.value);
                      if (!Number.isNaN(v)) stageOrClear(`${base}/Karma`, v, view.karma, "Karma");
                    }}
                  />
                  <input
                    type="number"
                    className="input input-num"
                    title="Fame"
                    aria-label="Fame"
                    value={currentFame}
                    onChange={(e) => {
                      const v = parseInt(e.target.value, 10);
                      if (!Number.isNaN(v)) stageOrClear(`${base}/Fame`, v, view.fame, "Fame");
                    }}
                  />
                  <input
                    type="number"
                    className="input input-num"
                    title="Bonus Lifespan"
                    aria-label="Bonus Lifespan"
                    value={currentLifespan}
                    onChange={(e) => {
                      const v = parseInt(e.target.value, 10);
                      if (!Number.isNaN(v)) {
                        stageOrClear(`${base}/BonusLifespan`, v, view.bonus_lifespan, "Bonus Lifespan");
                      }
                    }}
                  />
                </div>
              </div>
            </div>
          </section>
        </div>
      )}

      {/* SECTION: CULTIVATION & RESOURCES */}
      {section === "cultivation" && (
        <div className="animate-panel" style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Qi and spirit stones</h2>
                <p className="panel-desc">
                  Adjust gathered Qi, foundation stability, and wealth while keeping your natural realm progression intact.
                </p>
              </div>
            </div>
            <div className="row-list">
              <div className="field-row">
                <div>
                  <div className="field-label">Qi gathered</div>
                  <div className="field-sub">
                    Current stage base for {realmInfo?.label ?? currentRealm}:{" "}
                    <span className="tabular">{stageCap.toLocaleString()}</span>
                  </div>
                </div>
                <div className="field-controls">
                  <input
                    type="number"
                    step="any"
                    className="input input-num"
                    style={{ width: 156 }}
                    value={Number(currentQi.toFixed(2))}
                    onChange={(e) => {
                      const v = parseFloat(e.target.value);
                      if (!Number.isNaN(v)) {
                        stageOrClear(`${base}/Cultivation/Qi`, v, view.cultivation.qi, "Qi Gathered");
                      }
                    }}
                  />
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() =>
                      stageOrClear(
                        `${base}/Cultivation/Qi`,
                        Math.round(stageCap * 0.9),
                        view.cultivation.qi,
                        "Qi Gathered"
                      )
                    }
                  >
                    90% of stage
                  </button>
                </div>
              </div>

              <div className="field-row">
                <div>
                  <div className="field-label">Foundation</div>
                  <div className="field-sub">Cultivation stability (0 to 100)</div>
                </div>
                <div className="field-controls">
                  <input
                    type="range"
                    className="slider"
                    style={sliderStyle(currentFoundation, 0, 100)}
                    aria-label="Foundation slider"
                    min={0}
                    max={100}
                    value={currentFoundation}
                    onChange={(e) => {
                      const v = parseFloat(e.target.value);
                      if (!Number.isNaN(v)) {
                        stageOrClear(
                          `${base}/Cultivation/Foundation`,
                          v,
                          view.cultivation.foundation,
                          "Foundation"
                        );
                      }
                    }}
                  />
                  <input
                    type="number"
                    step="1"
                    className="input input-num"
                    value={Number(currentFoundation.toFixed(1))}
                    onChange={(e) => {
                      const v = parseFloat(e.target.value);
                      if (!Number.isNaN(v)) {
                        stageOrClear(
                          `${base}/Cultivation/Foundation`,
                          v,
                          view.cultivation.foundation,
                          "Foundation"
                        );
                      }
                    }}
                  />
                </div>
              </div>

              <div className="field-row">
                <div>
                  <div className="field-label">Spirit stones</div>
                  <div className="field-sub">
                    Currently {currentStones.toLocaleString()} stones
                  </div>
                </div>
                <div className="field-controls">
                  <input
                    type="number"
                    className="input input-num"
                    style={{ width: 156 }}
                    value={currentStones}
                    onChange={(e) => {
                      const v = parseInt(e.target.value, 10);
                      if (!Number.isNaN(v)) {
                        stageOrClear(`${base}/SpiritStones`, v, view.spirit_stones, "Spirit Stones");
                      }
                    }}
                  />
                  {stoneSteps.map((s) => (
                    <button
                      key={s.label}
                      type="button"
                      className="btn btn-sm"
                      onClick={() =>
                        stageOrClear(
                          `${base}/SpiritStones`,
                          currentStones + s.delta,
                          view.spirit_stones,
                          "Spirit Stones"
                        )
                      }
                    >
                      {s.label}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </section>

          <details className="panel">
            <summary className="disclosure-summary">
              Realm and stage override (leave closed to keep natural breakthroughs)
            </summary>
            <div className="row-list" style={{ borderTop: "1px solid var(--color-border)" }}>
              <div className="field-row">
                <div>
                  <div className="field-label">Major realm</div>
                  <div className="field-sub">Changing directly skips breakthrough rolls</div>
                </div>
                <div className="field-controls">
                  <select
                    className="select input-wide"
                    value={currentRealm}
                    onChange={(e) =>
                      stageOrClear(
                        `${base}/Cultivation/Realm`,
                        e.target.value,
                        view.cultivation.realm,
                        "Major Realm"
                      )
                    }
                  >
                    {view.catalogs.realms.map((r) => (
                      <option key={r.id} value={r.id}>
                        {r.label}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
              <div className="field-row">
                <div>
                  <div className="field-label">Stage</div>
                  <div className="field-sub">1 to {realmInfo?.stages ?? 4} for current realm</div>
                </div>
                <div className="field-controls">
                  <input
                    type="number"
                    min={1}
                    max={realmInfo?.stages ?? 9}
                    className="input input-num"
                    value={currentStage}
                    onChange={(e) => {
                      const v = parseInt(e.target.value, 10);
                      if (!Number.isNaN(v)) {
                        stageOrClear(
                          `${base}/Cultivation/Stage`,
                          v,
                          view.cultivation.stage,
                          "Cultivation Stage"
                        );
                      }
                    }}
                  />
                </div>
              </div>
            </div>
          </details>
        </div>
      )}

      {/* SECTION: ROOTS & TRAITS */}
      {section === "roots" && (
        <div className="animate-panel" style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Spiritual roots</h2>
                <p className="panel-desc">
                  Elements and purity (0 to 100). Higher purity improves cultivation efficiency.
                </p>
              </div>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() =>
                  updateAffinities([...currentAffinities, { element: "Fire", purity: 80 }])
                }
              >
                <Plus size={14} />
                <span>Add root</span>
              </button>
            </div>
            <div className="row-list">
              {currentAffinities.length === 0 ? (
                <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
                  No spiritual roots configured yet.
                </div>
              ) : (
                currentAffinities.map((aff, idx) => (
                  <div className="field-row" key={`${aff.element}-${idx}`}>
                    <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                      <select
                        className="select"
                        value={aff.element}
                        onChange={(e) => {
                          const next = currentAffinities.map((item, i) =>
                            i === idx ? { ...item, element: e.target.value } : item
                          );
                          updateAffinities(next);
                        }}
                      >
                        {view.catalogs.elements.map((el) => (
                          <option key={el} value={el}>
                            {el}
                          </option>
                        ))}
                      </select>
                      <span style={{ fontSize: 12.5, color: "var(--color-ink-muted)" }}>
                        Purity {aff.purity}%
                      </span>
                    </div>
                    <div className="field-controls">
                      <input
                        type="range"
                        className="slider"
                        style={sliderStyle(aff.purity, 1, 100)}
                        min={1}
                        max={100}
                        value={aff.purity}
                        onChange={(e) => {
                          const v = parseInt(e.target.value, 10);
                          if (!Number.isNaN(v)) {
                            const next = currentAffinities.map((item, i) =>
                              i === idx ? { ...item, purity: v } : item
                            );
                            updateAffinities(next);
                          }
                        }}
                      />
                      <input
                        type="number"
                        min={1}
                        max={100}
                        className="input input-num"
                        value={aff.purity}
                        onChange={(e) => {
                          const v = parseInt(e.target.value, 10);
                          if (!Number.isNaN(v)) {
                            const next = currentAffinities.map((item, i) =>
                              i === idx ? { ...item, purity: v } : item
                            );
                            updateAffinities(next);
                          }
                        }}
                      />
                      <button
                        type="button"
                        className="icon-btn"
                        aria-label="Remove affinity"
                        onClick={() =>
                          updateAffinities(currentAffinities.filter((_, i) => i !== idx))
                        }
                      >
                        <Trash2 size={14} />
                      </button>
                    </div>
                  </div>
                ))
              )}
            </div>
          </section>

          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Personality traits</h2>
                <p className="panel-desc">
                  {currentTraits.length} active. Tap any trait to add or remove it.
                </p>
              </div>
            </div>
            <div className="panel-body">
              <div className="chip-grid">
                {view.catalogs.traits.map((t) => {
                  const selected = currentTraits.includes(t);
                  return (
                    <button
                      key={t}
                      type="button"
                      className={`chip ${selected ? "is-selected" : ""}`}
                      aria-pressed={selected}
                      onClick={() => toggleTrait(t)}
                    >
                      {t}
                    </button>
                  );
                })}
              </div>
            </div>
          </section>
        </div>
      )}

      {/* SECTION: DAO & CRAFTS */}
      {section === "daos" && (
        <div className="animate-panel" style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Dao comprehension</h2>
                <p className="panel-desc">
                  Sorted highest first. Concepts stay synchronized automatically when you edit a Dao.
                </p>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <input
                  type="search"
                  className="input"
                  style={{ width: 136, height: 32 }}
                  placeholder="Filter Daos…"
                  value={daoFilter}
                  onChange={(e) => setDaoFilter(e.target.value)}
                />
                <select
                  className="select"
                  style={{ height: 32 }}
                  value={newDao}
                  onChange={(e) => setNewDao(e.target.value)}
                >
                  {view.catalogs.daos.map((d) => (
                    <option key={d} value={d}>
                      {d}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  className="btn btn-sm"
                  style={{ height: 32 }}
                  onClick={() =>
                    onStage({
                      op: "set",
                      pointer: `${base}/Dao/${newDao}`,
                      value: 15,
                      label: `Dao: ${newDao}`,
                    })
                  }
                >
                  <Plus size={14} />
                  <span>Add</span>
                </button>
              </div>
            </div>

            {displayedDaos.length === 0 ? (
              <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
                No matching Daos. Choose a Dao above to add one.
              </div>
            ) : (
              <div className="dao-grid">
                {displayedDaos.map(([name, state]) => {
                  const ptr = `${base}/Dao/${name}`;
                  return (
                    <div className="dao-cell" key={name}>
                      <div className="dao-cell-top">
                        <span className="field-label">{name}</span>
                        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                          {state.current !== state.original && (
                            <>
                              <span className="diff-pill">
                                {state.original.toFixed(0)} → {state.current.toFixed(0)}
                              </span>
                              <button
                                type="button"
                                className="undo-chip"
                                aria-label={`Reset ${name} Dao`}
                                onClick={() => onUnstage(ptr)}
                              >
                                <RotateCcw size={11} />
                              </button>
                            </>
                          )}
                          <input
                            type="number"
                            step="1"
                            min={0}
                            max={100}
                            className="input input-num"
                            style={{ width: 74, height: 30 }}
                            value={Number(state.current.toFixed(1))}
                            onChange={(e) => {
                              const v = parseFloat(e.target.value);
                              if (!Number.isNaN(v)) {
                                stageOrClear(ptr, v, state.original, `Dao: ${name}`);
                              }
                            }}
                          />
                        </div>
                      </div>
                      <input
                        type="range"
                        className="slider"
                        style={{ ...sliderStyle(state.current, 0, 100), width: "100%" }}
                        aria-label={`${name} Dao slider`}
                        min={0}
                        max={100}
                        step={0.5}
                        value={state.current}
                        onChange={(e) => {
                          const v = parseFloat(e.target.value);
                          if (!Number.isNaN(v)) {
                            stageOrClear(ptr, v, state.original, `Dao: ${name}`);
                          }
                        }}
                      />
                    </div>
                  );
                })}
              </div>
            )}
          </section>

          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Crafts and professions</h2>
                <p className="panel-desc">Alchemy, forging, formations, and other skills.</p>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <select
                  className="select"
                  style={{ height: 32 }}
                  value={newProf}
                  onChange={(e) => setNewProf(e.target.value)}
                >
                  {view.catalogs.professions.map((p) => (
                    <option key={p} value={p}>
                      {p}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  className="btn btn-sm"
                  style={{ height: 32 }}
                  onClick={() =>
                    onStage({
                      op: "set",
                      pointer: `${base}/Professions/${newProf}/Level`,
                      value: 20,
                      label: `Craft: ${newProf}`,
                    })
                  }
                >
                  <Plus size={14} />
                  <span>Add craft</span>
                </button>
              </div>
            </div>
            <div className="row-list">
              {displayedProfs.length === 0 ? (
                <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
                  No crafts learned yet.
                </div>
              ) : (
                displayedProfs.map(([name, state]) => (
                  <div className="field-row" key={name}>
                    <div>
                      <div className="field-label">{name}</div>
                      <div className="field-sub">Union tier {state.tier}</div>
                    </div>
                    <div className="field-controls">
                      <input
                        type="range"
                        className="slider"
                        style={sliderStyle(state.currentLevel, 0, 100)}
                        min={0}
                        max={100}
                        value={state.currentLevel}
                        onChange={(e) => {
                          const v = parseFloat(e.target.value);
                          if (!Number.isNaN(v)) {
                            stageOrClear(
                              `${base}/Professions/${name}/Level`,
                              v,
                              state.originalLevel,
                              `Craft: ${name}`
                            );
                          }
                        }}
                      />
                      <input
                        type="number"
                        step="1"
                        min={0}
                        max={100}
                        className="input input-num"
                        value={Number(state.currentLevel.toFixed(1))}
                        onChange={(e) => {
                          const v = parseFloat(e.target.value);
                          if (!Number.isNaN(v)) {
                            stageOrClear(
                              `${base}/Professions/${name}/Level`,
                              v,
                              state.originalLevel,
                              `Craft: ${name}`
                            );
                          }
                        }}
                      />
                    </div>
                  </div>
                ))
              )}
            </div>
          </section>
        </div>
      )}

      {/* SECTION: INVENTORY */}
      {section === "inventory" && (
        <section className="panel animate-panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Items in bag</h2>
              <p className="panel-desc">Adjust item quantities or quality.</p>
            </div>
            <input
              type="search"
              className="input input-wide"
              placeholder="Filter items…"
              value={invQuery}
              onChange={(e) => setInvQuery(e.target.value)}
            />
          </div>
          {filteredInventory.length === 0 ? (
            <div className="panel-body" style={{ color: "var(--color-ink-muted)" }}>
              {view.inventory.length === 0
                ? "Your bag is currently empty."
                : "No items match that filter."}
            </div>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Item</th>
                  <th>Category</th>
                  <th>Grade</th>
                  <th>Quality</th>
                  <th>Quantity</th>
                </tr>
              </thead>
              <tbody>
                {filteredInventory.map((item) => {
                  const countPtr = `${base}/Inventory/${item.index}/Count`;
                  const curCount = effectiveValue(pending, countPtr, item.count);
                  const qualPtr = `${base}/Inventory/${item.index}/Quality`;
                  const curQual = effectiveValue(pending, qualPtr, item.quality);
                  return (
                    <tr key={`${item.id}-${item.index}`}>
                      <td style={{ fontWeight: 500 }}>{item.name}</td>
                      <td style={{ color: "var(--color-ink-muted)" }}>{item.kind}</td>
                      <td className="tabular">{item.grade}</td>
                      <td>
                        <input
                          type="number"
                          step="0.05"
                          min={0}
                          max={1}
                          className="input input-num"
                          style={{ width: 84, height: 30 }}
                          value={Number(curQual.toFixed(2))}
                          onChange={(e) => {
                            const v = parseFloat(e.target.value);
                            if (!Number.isNaN(v)) {
                              stageOrClear(qualPtr, v, item.quality, `${item.name} Quality`);
                            }
                          }}
                        />
                      </td>
                      <td>
                        <input
                          type="number"
                          min={1}
                          className="input input-num"
                          style={{ width: 88, height: 30 }}
                          value={curCount}
                          onChange={(e) => {
                            const v = parseInt(e.target.value, 10);
                            if (!Number.isNaN(v)) {
                              stageOrClear(countPtr, v, item.count, `${item.name} Quantity`);
                            }
                          }}
                        />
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
