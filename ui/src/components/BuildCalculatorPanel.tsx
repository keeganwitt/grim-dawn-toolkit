import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import type {
  BuildInput,
  CalculatedBuild,
  CharacterSummary,
  Difficulty,
  GameDatabase,
  ItemEntry,
  RespecDraft,
  RespecPreview,
  SaveSourceKind,
} from "../types";
import { AttributesPanel } from "./AttributesPanel";
import { Character3DViewer } from "./Character3DViewer";
import { DevotionsPanel } from "./DevotionsPanel";
import { rarityClass } from "./ItemGrid";
import { MasteryIcons } from "./MasteryIcons";
import { SkillTreeCanvas } from "./SkillTreeCanvas";

const EQUIP_SLOTS = [
  "Head",
  "Shoulders",
  "Chest",
  "Hands",
  "Legs",
  "Feet",
  "Waist",
  "Amulet",
  "Ring Right",
  "Ring Left",
  "Medal",
  "Relic",
  "Main Hand",
  "Off Hand",
];

const RARITIES = ["", "Legendary", "Epic", "Rare", "Magical", "Common"];

type PlannerTab = "gear" | "skills" | "attributes" | "devotions";
type PickerMode = "item" | "component" | "augment";

interface SavedSpecBuild {
  title: string;
  input: BuildInput;
}

interface BuildCalculatorPanelProps {
  database: GameDatabase | null;
  loadedCharacterName: string | null;
  currentDraft: RespecDraft | null;
  activeRootPath: string | null;
  activeRootKind: SaveSourceKind;
  gameRunning: boolean;
  onCharacterCreated: (summary: CharacterSummary) => void;
}

function createBlankBuild(): BuildInput {
  return {
    level: 100,
    difficulty: "ultimate",
    draft: {
      selected_masteries: [],
      skill_ranks: {},
      devotion_stars: [],
      physique_points: 0,
      cunning_points: 0,
      spirit_points: 0,
    },
    equipped_items: {},
    slot_components: {},
    slot_augments: {},
  };
}

export function BuildCalculatorPanel({
  database,
  loadedCharacterName,
  currentDraft,
  activeRootPath,
  activeRootKind,
  gameRunning,
  onCharacterCreated,
}: BuildCalculatorPanelProps) {
  const [buildTitle, setBuildTitle] = useState("Speculative Lv 100 Build");
  const [buildInput, setBuildInput] = useState<BuildInput>(() => createBlankBuild());
  const [plannerTab, setPlannerTab] = useState<PlannerTab>("gear");
  const [preview, setPreview] = useState<RespecPreview | null>(null);
  const [sheet, setSheet] = useState<CalculatedBuild | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [picker, setPicker] = useState<{ slot: string; mode: PickerMode } | null>(null);
  const [selectedGearSlot, setSelectedGearSlot] = useState<string>("Head");
  const [specIsMale, setSpecIsMale] = useState(true);
  const [itemSearch, setItemSearch] = useState("");
  const [rarityFilter, setRarityFilter] = useState("");
  const [itemResults, setItemResults] = useState<ItemEntry[]>([]);
  const [itemTotal, setItemTotal] = useState(0);

  const [shareOpen, setShareOpen] = useState(false);
  const [exportCode, setExportCode] = useState("");
  const [importCode, setImportCode] = useState("");
  const [shareError, setShareError] = useState<string | null>(null);
  const [copiedCode, setCopiedCode] = useState(false);

  const [spawnOpen, setSpawnOpen] = useState(false);
  const [spawnName, setSpawnName] = useState("");
  const [spawnHardcore, setSpawnHardcore] = useState(false);
  const [spawning, setSpawning] = useState(false);

  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const handleSpawnCharacterFromBuild = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeRootPath || !spawnName.trim() || gameRunning || spawning) return;
    setSpawning(true);
    setError(null);
    try {
      const created = await api.createCharacterFromBuild({
        saveRoot: activeRootPath,
        sourceKind: activeRootKind,
        name: spawnName.trim(),
        isMale: specIsMale,
        hardcore: spawnHardcore,
        build: buildInput,
      });
      setSpawnOpen(false);
      setSpawnName("");
      onCharacterCreated(created);
    } catch (err) {
      setError(String(err));
    } finally {
      setSpawning(false);
    }
  };

  useEffect(() => {
    if (!shareOpen) return;
    let cancelled = false;
    setShareError(null);
    setCopiedCode(false);
    api
      .encodeBuildCode(buildTitle, buildInput)
      .then((code) => {
        if (!cancelled) setExportCode(code);
      })
      .catch((err) => {
        if (!cancelled) setShareError(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, [shareOpen, buildTitle, buildInput]);

  const handleCopyShareCode = async () => {
    if (!exportCode) return;
    try {
      await navigator.clipboard.writeText(exportCode);
      setCopiedCode(true);
    } catch {
      setShareError("Could not access clipboard automatically — select and copy the code manually.");
    }
  };

  const handleImportShareCode = async () => {
    const trimmed = importCode.trim();
    if (!trimmed) return;
    setShareError(null);
    try {
      const decoded = await api.decodeBuildCode(trimmed);
      setBuildTitle(decoded.title);
      setBuildInput({
        ...createBlankBuild(),
        ...decoded.input,
        slot_components: decoded.input.slot_components ?? {},
        slot_augments: decoded.input.slot_augments ?? {},
      });
      setImportCode("");
      setShareOpen(false);
      setNotice(`Imported offline build "${decoded.title}" from share code.`);
    } catch (err) {
      setShareError(String(err));
    }
  };

  useEffect(() => {
    if (!database) return;
    let cancelled = false;
    api
      .previewSpeculativeBuild(buildInput.level, buildInput.draft)
      .then((res) => {
        if (!cancelled) setPreview(res);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, [database, buildInput.level, buildInput.draft]);

  useEffect(() => {
    if (!database) return;
    let cancelled = false;
    api
      .calculateBuildSheet(buildInput)
      .then((res) => {
        if (!cancelled) {
          setSheet(res);
          setError(null);
        }
      })
      .catch((err) => !cancelled && setError(String(err)));
    return () => {
      cancelled = true;
    };
  }, [database, buildInput]);

  useEffect(() => {
    if (!picker) return;
    let cancelled = false;
    let slotFilter = "";
    if (picker.mode === "component") {
      slotFilter = "Component";
    } else if (picker.mode === "augment") {
      slotFilter = "Augment";
    } else if (picker.slot === "Ring Right" || picker.slot === "Ring Left") {
      slotFilter = "Ring";
    } else if (picker.slot === "Main Hand" || picker.slot === "Off Hand") {
      slotFilter = "";
    } else {
      slotFilter = picker.slot;
    }

    api
      .queryItems({
        query: itemSearch,
        slot: slotFilter,
        rarity: picker.mode === "item" ? rarityFilter || undefined : undefined,
        limit: 50,
        offset: 0,
      })
      .then((res) => {
        if (cancelled) return;
        let items = res.items;
        if (picker.mode === "item" && picker.slot === "Main Hand") {
          items = items.filter((i) => i.slot === "Weapon 1H" || i.slot === "Weapon 2H");
        } else if (picker.mode === "item" && picker.slot === "Off Hand") {
          items = items.filter(
            (i) => i.slot === "Weapon 1H" || i.slot === "Shield" || i.slot === "Off-Hand",
          );
        }
        setItemResults(items);
        setItemTotal(res.total);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [picker, itemSearch, rarityFilter]);

  const updateDraft = (updater: (prev: RespecDraft) => RespecDraft) => {
    setBuildInput((prev) => ({ ...prev, draft: updater(prev.draft) }));
  };

  const handleImportLoadedCharacter = async () => {
    setError(null);
    try {
      const inp = await api.getCharacterBuildInput();
      setBuildInput({
        ...inp,
        draft: currentDraft ?? inp.draft,
        slot_components: inp.slot_components ?? {},
        slot_augments: inp.slot_augments ?? {},
      });
      setBuildTitle(
        loadedCharacterName ? `${loadedCharacterName} (Speculative)` : "Imported Build",
      );
      setNotice(
        `Imported ${loadedCharacterName ?? "character"} into the Build Planner sandbox (your save file is not modified).`,
      );
    } catch (err) {
      setError(String(err));
    }
  };

  const handleNewBlankBuild = () => {
    setBuildInput(createBlankBuild());
    setBuildTitle("Speculative Lv 100 Build");
    setNotice("Started a fresh blank Level 100 build sandbox.");
  };

  const handleExportJson = () => {
    const payload: SavedSpecBuild = { title: buildTitle, input: buildInput };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${buildTitle.replace(/[\\/:*?"<>|]/g, "_") || "grim-dawn-build"}.json`;
    a.click();
    URL.revokeObjectURL(url);
    setNotice(`Downloaded "${a.download}".`);
  };

  const handleImportJson = async (file: File) => {
    try {
      const text = await file.text();
      const parsed = JSON.parse(text) as Partial<SavedSpecBuild> & Partial<BuildInput>;
      if (parsed.input && parsed.input.draft) {
        setBuildTitle(parsed.title || file.name.replace(/\.json$/i, ""));
        setBuildInput({
          ...createBlankBuild(),
          ...parsed.input,
          slot_components: parsed.input.slot_components ?? {},
          slot_augments: parsed.input.slot_augments ?? {},
        });
      } else if (parsed.draft) {
        setBuildTitle(file.name.replace(/\.json$/i, ""));
        setBuildInput({
          ...createBlankBuild(),
          ...(parsed as BuildInput),
          slot_components: parsed.slot_components ?? {},
          slot_augments: parsed.slot_augments ?? {},
        });
      } else {
        throw new Error("Unrecognized build JSON format.");
      }
      setNotice(`Loaded speculative build from "${file.name}".`);
      setError(null);
    } catch (err) {
      setError(`Failed to load build JSON: ${String(err)}`);
    }
  };

  const applyPickerSelection = (slot: string, mode: PickerMode, itemId: string | null) => {
    setBuildInput((prev) => {
      if (mode === "item") {
        const nextItems = { ...prev.equipped_items };
        const nextComps = { ...(prev.slot_components ?? {}) };
        const nextAugs = { ...(prev.slot_augments ?? {}) };
        if (!itemId) {
          delete nextItems[slot];
          delete nextComps[slot];
          delete nextAugs[slot];
        } else {
          nextItems[slot] = itemId;
        }
        return {
          ...prev,
          equipped_items: nextItems,
          slot_components: nextComps,
          slot_augments: nextAugs,
        };
      }
      if (mode === "component") {
        const nextComps = { ...(prev.slot_components ?? {}) };
        if (!itemId) delete nextComps[slot];
        else nextComps[slot] = itemId;
        return { ...prev, slot_components: nextComps };
      }
      const nextAugs = { ...(prev.slot_augments ?? {}) };
      if (!itemId) delete nextAugs[slot];
      else nextAugs[slot] = itemId;
      return { ...prev, slot_augments: nextAugs };
    });
    setPicker(null);
  };

  const sortedDamageBonuses = useMemo(() => {
    if (!sheet) return [];
    return Object.entries(sheet.damage_bonuses_pct)
      .filter(([, v]) => Math.abs(v) > 0.01)
      .sort((a, b) => b[1] - a[1]);
  }, [sheet]);

  const renderPlannerSlot = (slotKey: string, sizeClass: string, placeholder: string) => {
    const summary = sheet?.equipped_summaries?.[slotKey] ?? null;
    const eqId = buildInput.equipped_items[slotKey];
    const isSelected = selectedGearSlot === slotKey;
    return (
      <button
        key={slotKey}
        type="button"
        className={`gd-equip-slot ${sizeClass} ${rarityClass(summary?.rarity)} ${
          eqId ? "filled" : "empty"
        } ${isSelected ? "selected" : ""}`}
        title={
          summary
            ? `${slotKey}: ${summary.name}${summary.component_name ? ` · ${summary.component_name}` : ""}${summary.augment_name ? ` · ${summary.augment_name}` : ""}`
            : `${slotKey} (Empty — click to select, double-click to equip)`
        }
        onClick={() => setSelectedGearSlot(slotKey)}
        onDoubleClick={() => {
          setSelectedGearSlot(slotKey);
          setItemSearch("");
          setRarityFilter("");
          setPicker({ slot: slotKey, mode: "item" });
        }}
      >
        {summary?.icon_data_url ? (
          <img src={summary.icon_data_url} alt={summary.name} draggable={false} />
        ) : eqId ? (
          <span className="gd-equip-placeholder">
            {(summary?.name ?? eqId.split("/").pop()?.replace(".dbr", "") ?? placeholder).slice(0, 10)}
          </span>
        ) : (
          <span className="gd-equip-placeholder">{placeholder}</span>
        )}
        {(summary?.component_id || summary?.augment_id) && (
          <span
            className="gd-equip-gem"
            title={[summary.component_name, summary.augment_name].filter(Boolean).join(" · ")}
          />
        )}
      </button>
    );
  };

  if (!database) {
    return (
      <div className="panel-card">
        <p style={{ color: "var(--text-muted)", margin: 0 }}>
          Select a Grim Dawn installation folder first to use the Build Planner.
        </p>
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
      <div className="panel-card planner-topbar">
        <div className="btn-row" style={{ alignItems: "center", flex: 1 }}>
          <MasteryIcons
            database={database}
            masteryIndices={buildInput.draft.selected_masteries}
            size={28}
          />
          <input
            type="text"
            value={buildTitle}
            onChange={(e) => setBuildTitle(e.target.value)}
            style={{ width: 220, fontWeight: 600 }}
            aria-label="Speculative build name"
          />
          <label style={{ fontSize: 12.5, display: "inline-flex", alignItems: "center", gap: 6 }}>
            Lv
            <input
              type="number"
              min={1}
              max={100}
              value={buildInput.level}
              onChange={(e) =>
                setBuildInput((p) => ({
                  ...p,
                  level: Math.max(1, Math.min(100, Number(e.target.value) || 1)),
                }))
              }
              style={{ width: 62 }}
            />
          </label>
          <div className="mode-toggle" role="group" aria-label="Difficulty">
            {(["normal", "elite", "ultimate"] as Difficulty[]).map((d) => (
              <button
                key={d}
                type="button"
                className={`mode-toggle-btn ${buildInput.difficulty === d ? "active" : ""}`}
                onClick={() => setBuildInput((p) => ({ ...p, difficulty: d }))}
              >
                {d[0].toUpperCase() + d.slice(1)}
              </button>
            ))}
          </div>
        </div>

        <div className="btn-row" style={{ alignItems: "center" }}>
          <button type="button" onClick={handleNewBlankBuild}>
            New Blank Lv 100
          </button>
          {loadedCharacterName && (
            <button
              type="button"
              className="primary"
              onClick={() => void handleImportLoadedCharacter()}
            >
              Import {loadedCharacterName}
            </button>
          )}
          <button
            type="button"
            disabled={!activeRootPath || gameRunning}
            title={
              gameRunning
                ? "Close Grim Dawn before creating a character"
                : "Create a new playable character from this speculative build"
            }
            onClick={() => {
              setSpawnName(buildTitle.replace(/[^a-zA-Z0-9 _-]/g, "").slice(0, 28) || "NewHero");
              setSpawnOpen(true);
            }}
          >
            Create Character…
          </button>
          <button
            type="button"
            className="primary"
            onClick={() => {
              setImportCode("");
              setShareOpen(true);
            }}
          >
            Share / Import Code…
          </button>
          <button type="button" onClick={handleExportJson}>
            Save JSON
          </button>
          <button type="button" onClick={() => fileInputRef.current?.click()}>
            Load JSON
          </button>
          <input
            ref={fileInputRef}
            type="file"
            accept=".json,application/json"
            style={{ display: "none" }}
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) void handleImportJson(f);
              e.currentTarget.value = "";
            }}
          />
        </div>
      </div>

      <div className="planner-subbar">
        <div className="btn-row">
          {(
            [
              ["gear", `Gear & Sockets (${Object.keys(buildInput.equipped_items).length}/14)`],
              ["skills", "Skills & Masteries"],
              ["attributes", "Attributes"],
              ["devotions", `Devotions (${buildInput.draft.devotion_stars.length})`],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              className={plannerTab === id ? "primary" : ""}
              onClick={() => setPlannerTab(id)}
            >
              {label}
            </button>
          ))}
        </div>

        {preview && (
          <div className="budget-strip">
            <div
              className={`budget-pill ${preview.budgets.available_skill_points < 0 ? "over" : ""}`}
            >
              Skill Pts<strong>{preview.budgets.available_skill_points}</strong>
            </div>
            <div
              className={`budget-pill ${preview.budgets.available_attribute_points < 0 ? "over" : ""}`}
            >
              Attr Pts<strong>{preview.budgets.available_attribute_points}</strong>
            </div>
            <div
              className={`budget-pill ${preview.budgets.available_devotion_points < 0 ? "over" : ""}`}
            >
              Dev Pts<strong>{preview.budgets.available_devotion_points}</strong>
            </div>
          </div>
        )}
      </div>

      {notice && (
        <div className="banner success">
          <span>{notice}</span>
          <button type="button" onClick={() => setNotice(null)}>
            Dismiss
          </button>
        </div>
      )}
      {error && <div className="banner error">{error}</div>}

      <div className="planner-main-grid">
        <div style={{ minWidth: 0 }}>
          {plannerTab === "gear" && (
            <div className="panel-card" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                <div>
                  <h3 style={{ margin: 0, color: "var(--gold)" }}>
                    Speculative Gear, Components &amp; Augments
                  </h3>
                  <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                    Click a slot to manage Item / Component / Augment · Double-click any slot to pick an item
                  </span>
                </div>
                <div className="btn-row" style={{ alignItems: "center" }}>
                  <div className="mode-toggle" role="group" aria-label="3D model gender">
                    <button
                      type="button"
                      className={`mode-toggle-btn ${specIsMale ? "active" : ""}`}
                      onClick={() => setSpecIsMale(true)}
                    >
                      ♂ Male
                    </button>
                    <button
                      type="button"
                      className={`mode-toggle-btn ${!specIsMale ? "active" : ""}`}
                      onClick={() => setSpecIsMale(false)}
                    >
                      ♀ Female
                    </button>
                  </div>
                  {Object.keys(buildInput.equipped_items).length > 0 && (
                    <button
                      type="button"
                      className="danger"
                      style={{ padding: "4px 10px", fontSize: 12 }}
                      onClick={() =>
                        setBuildInput((p) => ({
                          ...p,
                          equipped_items: {},
                          slot_components: {},
                          slot_augments: {},
                        }))
                      }
                    >
                      Clear All Gear
                    </button>
                  )}
                </div>
              </div>

              <div className="planner-paperdoll-wrap">
                <div className="gd-paperdoll-frame">
                  <div className="gd-paperdoll-col">
                    {renderPlannerSlot("Main Hand", "slot-weapon", "Main")}
                    {renderPlannerSlot("Chest", "slot-chest", "Chest")}
                    {renderPlannerSlot("Legs", "slot-legs", "Legs")}
                  </div>

                  <div className="gd-paperdoll-center">
                    <div className="gd-paperdoll-head-row">
                      <div className="gd-paperdoll-mini-stack">
                        <button
                          type="button"
                          className="gd-weapon-swap-btn"
                          title={`Toggle 3D preview model (${specIsMale ? "Male" : "Female"})`}
                          onClick={() => setSpecIsMale((v) => !v)}
                        >
                          <span className="gd-weapon-swap-arrows">{specIsMale ? "♂" : "♀"}</span>
                          <span className="gd-weapon-swap-num">{specIsMale ? "M" : "F"}</span>
                        </button>
                        {renderPlannerSlot("Ring Left", "slot-small", "Ring")}
                      </div>

                      {renderPlannerSlot("Head", "slot-head", "Head")}

                      <div className="gd-paperdoll-mini-stack">
                        {renderPlannerSlot("Amulet", "slot-small", "Amulet")}
                        {renderPlannerSlot("Ring Right", "slot-small", "Ring")}
                      </div>
                    </div>

                    <Character3DViewer
                      characterSha="speculative"
                      speculative={{
                        isMale: specIsMale,
                        equippedItems: buildInput.equipped_items,
                      }}
                      embedded
                      database={database}
                      masteryIndices={buildInput.draft.selected_masteries}
                      className={sheet?.class_name ?? preview?.diff.class_name_after ?? "Classless"}
                      characterName={`Level ${buildInput.level} Build`}
                    />

                    <div className="gd-paperdoll-belt-row">
                      {renderPlannerSlot("Relic", "slot-small", "Relic")}
                      {renderPlannerSlot("Waist", "slot-belt", "Waist")}
                      {renderPlannerSlot("Medal", "slot-small", "Medal")}
                    </div>
                  </div>

                  <div className="gd-paperdoll-col">
                    {renderPlannerSlot("Off Hand", "slot-weapon", "Off")}
                    {renderPlannerSlot("Shoulders", "slot-square", "Shoulders")}
                    {renderPlannerSlot("Hands", "slot-square", "Hands")}
                    {renderPlannerSlot("Feet", "slot-square", "Feet")}
                  </div>
                </div>

                {(() => {
                  const summary = sheet?.equipped_summaries?.[selectedGearSlot] ?? null;
                  const eqId = buildInput.equipped_items[selectedGearSlot];
                  const fallbackLabel = eqId
                    ? eqId.split("/").pop()?.replace(".dbr", "") ?? eqId
                    : null;
                  return (
                    <div className={`planner-slot-detail ${rarityClass(summary?.rarity)}`}>
                      <div className="planner-gear-top">
                        <div className="gear-icon-box" style={{ width: 56, height: 56 }}>
                          {summary?.icon_data_url ? (
                            <img src={summary.icon_data_url} alt={summary.name} draggable={false} />
                          ) : (
                            <span>{selectedGearSlot.slice(0, 4)}</span>
                          )}
                        </div>
                        <div style={{ minWidth: 0, flex: 1 }}>
                          <div style={{ fontSize: 11, color: "var(--text-muted)", textTransform: "uppercase" }}>
                            Selected Slot: {selectedGearSlot}
                          </div>
                          <div style={{ fontSize: 15, fontWeight: 700, color: "var(--gold)" }}>
                            {summary?.name ?? fallbackLabel ?? "Empty Slot"}
                          </div>
                          <div className="badge-row" style={{ marginTop: 4 }}>
                            {summary?.rarity && <span className="badge gold">{summary.rarity}</span>}
                            {summary && summary.level_req > 0 && (
                              <span className="badge">Req Lv {summary.level_req}</span>
                            )}
                            {summary && summary.armor > 0 && (
                              <span className="badge ok">{summary.armor} Armor</span>
                            )}
                          </div>
                        </div>
                      </div>

                      <div className="planner-socket-rows">
                        <div className="planner-socket-row">
                          <span>Component:</span>
                          <strong style={{ color: summary?.component_name ? "var(--gold)" : "var(--text-muted)" }}>
                            {summary?.component_name ?? "None"}
                          </strong>
                        </div>
                        <div className="planner-socket-row">
                          <span>Augment:</span>
                          <strong style={{ color: summary?.augment_name ? "var(--ok)" : "var(--text-muted)" }}>
                            {summary?.augment_name ?? "None"}
                          </strong>
                        </div>
                      </div>

                      <div className="btn-row">
                        <button
                          type="button"
                          className="primary"
                          onClick={() => {
                            setItemSearch("");
                            setRarityFilter("");
                            setPicker({ slot: selectedGearSlot, mode: "item" });
                          }}
                        >
                          {eqId ? "Change Item…" : "Pick Item…"}
                        </button>
                        <button
                          type="button"
                          disabled={!eqId}
                          onClick={() => {
                            setItemSearch("");
                            setPicker({ slot: selectedGearSlot, mode: "component" });
                          }}
                        >
                          {summary?.component_id ? "Change Component…" : "+ Component…"}
                        </button>
                        <button
                          type="button"
                          disabled={!eqId}
                          onClick={() => {
                            setItemSearch("");
                            setPicker({ slot: selectedGearSlot, mode: "augment" });
                          }}
                        >
                          {summary?.augment_id ? "Change Augment…" : "+ Augment…"}
                        </button>
                        {eqId && (
                          <button
                            type="button"
                            className="danger"
                            onClick={() => applyPickerSelection(selectedGearSlot, "item", null)}
                          >
                            Unequip
                          </button>
                        )}
                      </div>

                      <div className="planner-slot-quicklist">
                        {EQUIP_SLOTS.map((slot) => {
                          const s = sheet?.equipped_summaries?.[slot];
                          const filled = Boolean(buildInput.equipped_items[slot]);
                          return (
                            <button
                              key={slot}
                              type="button"
                              className={`gd-mini-btn ${selectedGearSlot === slot ? "active" : ""}`}
                              onClick={() => setSelectedGearSlot(slot)}
                            >
                              {slot}
                              {filled ? (s?.component_id || s?.augment_id ? " ●" : " •") : ""}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  );
                })()}
              </div>
            </div>
          )}

          {plannerTab === "skills" && preview && (
            <SkillTreeCanvas
              database={database}
              draft={buildInput.draft}
              preview={preview}
              onUpdateDraft={updateDraft}
            />
          )}

          {plannerTab === "attributes" && preview && (
            <AttributesPanel
              database={database}
              draft={buildInput.draft}
              preview={preview}
              onUpdateDraft={updateDraft}
            />
          )}

          {plannerTab === "devotions" && preview && (
            <DevotionsPanel
              database={database}
              draft={buildInput.draft}
              preview={preview}
              onUpdateDraft={updateDraft}
            />
          )}
        </div>

        <aside className="inspector-card planner-sheet">
          {sheet ? (
            <>
              <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                <MasteryIcons
                  database={database}
                  masteryIndices={buildInput.draft.selected_masteries}
                  size={30}
                />
                <div>
                  <h3 style={{ margin: 0 }}>
                    Lv {sheet.level} {sheet.class_name}
                  </h3>
                  <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                    {sheet.difficulty[0].toUpperCase() + sheet.difficulty.slice(1)} Difficulty
                  </div>
                </div>
              </div>

              <div className="badge-row" style={{ marginTop: 0 }}>
                <span className="badge gold">HP {sheet.health.toLocaleString()}</span>
                <span className="badge">Energy {sheet.energy.toLocaleString()}</span>
                <span className="badge ok">Armor {sheet.total_armor.toLocaleString()}</span>
              </div>

              <div className="gd-stat-section">
                <div className="gd-stat-heading">Attributes &amp; Combat</div>
                <div className="gd-stat-row">
                  <span>Physique / Cunning / Spirit</span>
                  <strong>
                    {sheet.physique} / {sheet.cunning} / {sheet.spirit}
                  </strong>
                </div>
                <div className="gd-stat-row">
                  <span>Offensive / Defensive Ability</span>
                  <strong>
                    {sheet.offensive_ability} / {sheet.defensive_ability}
                  </strong>
                </div>
                <div className="gd-stat-row">
                  <span>Crit Damage</span>
                  <strong>+{Math.round(sheet.crit_damage_pct)}%</strong>
                </div>
                <div className="gd-stat-row">
                  <span>Attack / Cast / Run Speed</span>
                  <strong>
                    {Math.round(sheet.attack_speed_pct)}% / {Math.round(sheet.cast_speed_pct)}% /{" "}
                    {Math.round(sheet.run_speed_pct)}%
                  </strong>
                </div>
              </div>

              <div className="gd-stat-section">
                <div className="gd-stat-heading">Resistances ({sheet.difficulty})</div>
                <table className="diff-table" style={{ marginTop: 2, fontSize: 12 }}>
                  <tbody>
                    {sheet.resistances.map((r) => (
                      <tr key={r.name}>
                        <td>{r.name}</td>
                        <td style={{ textAlign: "right" }}>
                          <span
                            style={{
                              color:
                                r.effective >= r.cap
                                  ? "var(--ok)"
                                  : r.effective < 0
                                    ? "var(--err)"
                                    : "var(--text)",
                              fontWeight: 600,
                            }}
                          >
                            {r.effective}%
                          </span>
                          <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
                            {" "}
                            /{r.cap}%{r.overcap > 0 ? ` (+${r.overcap}%)` : ""}
                          </span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>

              {sortedDamageBonuses.length > 0 && (
                <div className="gd-stat-section">
                  <div className="gd-stat-heading">Damage Bonuses</div>
                  <div className="badge-row" style={{ marginTop: 2 }}>
                    {sortedDamageBonuses.map(([k, v]) => (
                      <span key={k} className="badge gold">
                        +{Math.round(v)}% {k}
                      </span>
                    ))}
                  </div>
                </div>
              )}

              {sheet.effective_skills.length > 0 && (
                <div className="gd-stat-section">
                  <div className="gd-stat-heading">
                    Effective Skills ({sheet.effective_skills.length})
                  </div>
                  <div style={{ maxHeight: 200, overflowY: "auto" }}>
                    <table className="diff-table" style={{ fontSize: 11.5 }}>
                      <tbody>
                        {sheet.effective_skills.map((s) => (
                          <tr key={s.skill_id}>
                            <td>{s.skill_name}</td>
                            <td style={{ textAlign: "right", whiteSpace: "nowrap" }}>
                              <strong style={{ color: "var(--gold)" }}>
                                {s.effective}/{s.max_level}
                              </strong>
                              {s.bonus > 0 && (
                                <span style={{ color: "var(--ok)" }}> (+{s.bonus})</span>
                              )}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              )}

              {sheet.unsupported_modifiers.length > 0 && (
                <div className="gd-stat-section">
                  <div className="gd-stat-heading">Unmodeled / Conditional</div>
                  <ul
                    style={{
                      margin: "2px 0 0 16px",
                      padding: 0,
                      fontSize: 11,
                      color: "var(--text-muted)",
                    }}
                  >
                    {sheet.unsupported_modifiers.slice(0, 6).map((u, idx) => (
                      <li key={idx}>{u}</li>
                    ))}
                  </ul>
                </div>
              )}
            </>
          ) : (
            <p className="inspector-desc">Calculating build sheet…</p>
          )}
        </aside>
      </div>

      {spawnOpen && (
        <div className="modal-backdrop" onClick={() => setSpawnOpen(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <h3>Create Playable Character from Build</h3>
            <p style={{ margin: 0, fontSize: 12.5, color: "var(--text-muted)" }}>
              Creates a new <code>_&lt;Name&gt;/player.gdc</code> in your active save folder with
              this build&apos;s level, difficulty, masteries, skills, attributes, devotions, and
              equipped gear (including components &amp; augments).
            </p>
            <form
              onSubmit={(e) => void handleSpawnCharacterFromBuild(e)}
              style={{ display: "flex", flexDirection: "column", gap: 12 }}
            >
              <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 13 }}>
                Character Name
                <input
                  type="text"
                  maxLength={32}
                  value={spawnName}
                  onChange={(e) => setSpawnName(e.target.value)}
                  placeholder="Enter new character name"
                  autoFocus
                />
              </label>
              <div className="btn-row" style={{ alignItems: "center" }}>
                <div className="mode-toggle" role="group" aria-label="Character gender">
                  <button
                    type="button"
                    className={`mode-toggle-btn ${specIsMale ? "active" : ""}`}
                    onClick={() => setSpecIsMale(true)}
                  >
                    ♂ Male
                  </button>
                  <button
                    type="button"
                    className={`mode-toggle-btn ${!specIsMale ? "active" : ""}`}
                    onClick={() => setSpecIsMale(false)}
                  >
                    ♀ Female
                  </button>
                </div>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 13 }}>
                  <input
                    type="checkbox"
                    checked={spawnHardcore}
                    onChange={(e) => setSpawnHardcore(e.target.checked)}
                  />
                  Hardcore
                </label>
              </div>
              <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
                <button type="button" onClick={() => setSpawnOpen(false)} disabled={spawning}>
                  Cancel
                </button>
                <button
                  type="submit"
                  className="primary"
                  disabled={!spawnName.trim() || gameRunning || spawning}
                >
                  {spawning ? "Creating…" : "Create Character"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {shareOpen && (
        <div className="modal-backdrop" onClick={() => setShareOpen(false)}>
          <div className="modal craft-modal" onClick={(e) => e.stopPropagation()}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <h3>Offline Build Share Code</h3>
              <button type="button" onClick={() => setShareOpen(false)}>
                Close
              </button>
            </div>

            <p style={{ margin: 0, fontSize: 12.5, color: "var(--text-muted)" }}>
              Share codes (<code>GDT1:…</code>) are 100% offline and self-contained — they encode
              your build&apos;s level, difficulty, masteries, skills, attributes, devotions, gear,
              components, and augments with built-in checksum verification.
            </p>

            {shareError && (
              <div className="banner error" style={{ marginBottom: 0 }}>
                <span>{shareError}</span>
              </div>
            )}

            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <strong style={{ fontSize: 13, color: "var(--gold)" }}>
                  Export Current Build ({exportCode.length} chars)
                </strong>
                <button
                  type="button"
                  className="primary"
                  disabled={!exportCode}
                  onClick={() => void handleCopyShareCode()}
                >
                  {copiedCode ? "Copied!" : "Copy Share Code"}
                </button>
              </div>
              <textarea
                className="share-code-box"
                readOnly
                rows={4}
                value={exportCode}
                onFocus={(e) => e.currentTarget.select()}
              />
            </div>

            <div
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 6,
                borderTop: "1px solid var(--border)",
                paddingTop: 12,
              }}
            >
              <strong style={{ fontSize: 13, color: "var(--gold)" }}>
                Import Build from Code
              </strong>
              <textarea
                className="share-code-box"
                rows={4}
                placeholder="Paste a GDT1:… build code here"
                value={importCode}
                onChange={(e) => setImportCode(e.target.value)}
              />
              <div style={{ display: "flex", justifyContent: "flex-end" }}>
                <button
                  type="button"
                  className="primary"
                  disabled={!importCode.trim()}
                  onClick={() => void handleImportShareCode()}
                >
                  Load Build from Code
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {picker && (
        <div className="modal-backdrop" onClick={() => setPicker(null)}>
          <div className="modal craft-modal" onClick={(e) => e.stopPropagation()}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <h3>
                {picker.mode === "item"
                  ? `Equip Item — ${picker.slot}`
                  : picker.mode === "component"
                    ? `Attach Component — ${picker.slot}`
                    : `Attach Augment — ${picker.slot}`}
              </h3>
              <div className="btn-row">
                <button
                  type="button"
                  className="danger"
                  onClick={() => applyPickerSelection(picker.slot, picker.mode, null)}
                >
                  Clear {picker.mode}
                </button>
                <button type="button" onClick={() => setPicker(null)}>
                  Close
                </button>
              </div>
            </div>

            <div className="btn-row">
              <input
                type="search"
                placeholder={`Search ${picker.mode}s by name…`}
                value={itemSearch}
                onChange={(e) => setItemSearch(e.target.value)}
                style={{ flex: 1 }}
                autoFocus
              />
              {picker.mode === "item" && (
                <select value={rarityFilter} onChange={(e) => setRarityFilter(e.target.value)}>
                  {RARITIES.map((r) => (
                    <option key={r || "all"} value={r}>
                      {r || "All Rarities"}
                    </option>
                  ))}
                </select>
              )}
            </div>

            <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
              Showing {itemResults.length} of {itemTotal.toLocaleString()} matching local records
            </div>

            <div style={{ maxHeight: 380, overflow: "auto" }}>
              <table className="diff-table">
                <thead>
                  <tr>
                    <th>Name</th>
                    <th>Slot</th>
                    <th>Rarity</th>
                    <th>Lv</th>
                    <th>Armor</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {itemResults.map((item) => (
                    <tr key={item.id}>
                      <td>
                        <div style={{ fontWeight: 600 }}>{item.name}</div>
                        {item.set_name && (
                          <div style={{ fontSize: 11, color: "var(--gold)" }}>
                            Set: {item.set_name}
                          </div>
                        )}
                      </td>
                      <td>{item.slot}</td>
                      <td>{item.rarity}</td>
                      <td>{item.level_req}</td>
                      <td>{item.stats.armor > 0 ? item.stats.armor : "—"}</td>
                      <td style={{ textAlign: "right" }}>
                        <button
                          type="button"
                          className="primary"
                          style={{ padding: "3px 10px", fontSize: 12 }}
                          onClick={() => applyPickerSelection(picker.slot, picker.mode, item.id)}
                        >
                          Select
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
