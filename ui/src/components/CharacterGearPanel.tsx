import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "../api";
import type {
  CalculatedBuild,
  CharacterEquipmentOverview,
  CharacterInventoryView,
  ContainerRef,
  CraftItemRequest,
  EquippedSlotView,
  GameDatabase,
  GridItemView,
  LoadedCharacterPayload,
  StatBlock,
} from "../types";
import { Character3DViewer } from "./Character3DViewer";
import { CraftItemModal } from "./CraftItemModal";
import { ItemGrid, rarityClass } from "./ItemGrid";
import { MasteryIcons } from "./MasteryIcons";

interface CharacterGearPanelProps {
  database: GameDatabase | null;
  masteryIndices: number[];
  characterSha: string;
  saveFormatLabel?: string;
  blockVersions?: string;
  renaming: boolean;
  gameRunning: boolean;
  onRename: (newName: string) => Promise<void>;
  onUpdateCurrency: (money: number, tributes: number) => Promise<void>;
  onInventoryMutated: (refreshed: LoadedCharacterPayload | null, message: string) => void;
  onOpenClone: () => void;
  onOpenInventoryTab: () => void;
}

interface InspectedItem {
  slotLabel: string;
  item_id: string;
  display_name: string;
  rarity: string | null;
  level_req: number;
  armor: number;
  stack_count?: number;
  set_name: string | null;
  component_name: string | null;
  augment_name: string | null;
  icon_data_url: string | null;
  stats: StatBlock | null;
}

const RESIST_ROWS: Array<Array<{ key: string; short: string; icon: string; color: string }>> = [
  [
    { key: "Fire", short: "Fire", icon: "🔥", color: "#f07c3e" },
    { key: "Cold", short: "Cold", icon: "❄", color: "#6cc4ff" },
    { key: "Lightning", short: "Ltng", icon: "⚡", color: "#5fa8ff" },
    { key: "Poison & Acid", short: "Acid", icon: "🧪", color: "#7bd959" },
    { key: "Pierce", short: "Prc", icon: "🗡", color: "#d45c5c" },
  ],
  [
    { key: "Bleeding", short: "Bld", icon: "🩸", color: "#c93b47" },
    { key: "Vitality", short: "Vit", icon: "💀", color: "#cf496c" },
    { key: "Aether", short: "Aeth", icon: "✦", color: "#4fe0c5" },
    { key: "Chaos", short: "Chaos", icon: "✴", color: "#d6426d" },
    { key: "Physical", short: "Phys", icon: "🛡", color: "#c7beb0" },
  ],
];

function formatPlayTime(seconds: number): string {
  const hours = Math.floor(seconds / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  return `${hours}h ${mins}m`;
}

function fromEquippedSlot(slot: EquippedSlotView): InspectedItem | null {
  if (!slot.item_id || !slot.display_name) return null;
  return {
    slotLabel: slot.slot,
    item_id: slot.item_id,
    display_name: slot.display_name,
    rarity: slot.rarity,
    level_req: slot.level_req,
    armor: slot.armor,
    set_name: slot.set_name,
    component_name: slot.component_name,
    augment_name: slot.augment_name,
    icon_data_url: slot.icon_data_url,
    stats: slot.stats,
  };
}

function fromGridItem(bagLabel: string, item: GridItemView): InspectedItem {
  return {
    slotLabel: bagLabel,
    item_id: item.item_id,
    display_name: item.display_name,
    rarity: item.rarity,
    level_req: item.level_req,
    armor: item.armor,
    stack_count: item.stack_count,
    set_name: item.set_name,
    component_name: item.component_name,
    augment_name: item.augment_name,
    icon_data_url: item.icon_data_url,
    stats: item.stats,
  };
}

export function CharacterGearPanel({
  database,
  masteryIndices,
  characterSha,
  saveFormatLabel,
  blockVersions,
  renaming,
  gameRunning,
  onRename,
  onUpdateCurrency,
  onInventoryMutated,
  onOpenClone,
  onOpenInventoryTab,
}: CharacterGearPanelProps) {
  const [overview, setOverview] = useState<CharacterEquipmentOverview | null>(null);
  const [sheet, setSheet] = useState<CalculatedBuild | null>(null);
  const [inventory, setInventory] = useState<CharacterInventoryView | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [weaponSet, setWeaponSet] = useState<1 | 2>(1);
  const [extraBagIndex, setExtraBagIndex] = useState<number>(1);
  const [inspected, setInspected] = useState<InspectedItem | null>(null);

  const [editingName, setEditingName] = useState(false);
  const [nameInput, setNameInput] = useState("");
  const [editingCurrency, setEditingCurrency] = useState(false);
  const [moneyInput, setMoneyInput] = useState(0);
  const [tributesInput, setTributesInput] = useState(0);
  const [savingCurrency, setSavingCurrency] = useState(false);
  const [craftOpen, setCraftOpen] = useState(false);
  const [crafting, setCrafting] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    Promise.all([
      api.getCharacterEquipment(),
      api.getCharacterInventory(),
      api
        .getCharacterBuildInput()
        .then((inp) => api.calculateBuildSheet(inp))
        .catch(() => null),
    ])
      .then(([eqRes, invRes, calcRes]) => {
        if (cancelled) return;
        setOverview(eqRes);
        setInventory(invRes);
        setSheet(calcRes);
        setNameInput(eqRes.name);
        setMoneyInput(eqRes.money);
        setTributesInput(eqRes.tributes);
        setWeaponSet(eqRes.use_alternate_weapons ? 2 : 1);
        setExtraBagIndex(invRes.bags.length > 1 ? 1 : 0);
        const firstEquipped = eqRes.slots.find((s) => s.item_id !== null);
        setInspected(firstEquipped ? fromEquippedSlot(firstEquipped) : null);
        setError(null);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [characterSha]);

  const slotMap = useMemo(() => {
    const map = new Map<string, EquippedSlotView>();
    if (overview) {
      for (const s of overview.slots) {
        map.set(s.slot, s);
      }
    }
    return map;
  }, [overview]);

  const resistMap = useMemo(() => {
    const map = new Map<string, { effective: number; uncapped: number; cap: number; overcap: number }>();
    if (sheet) {
      for (const r of sheet.resistances) {
        map.set(r.name, r);
      }
    }
    return map;
  }, [sheet]);

  const renderPaperdollSlot = useCallback(
    (slotKey: string, sizeClass: string, placeholder: string) => {
      const slot = slotMap.get(slotKey);
      const isSelected = Boolean(
        slot?.item_id && inspected?.slotLabel === slot.slot && inspected.item_id === slot.item_id,
      );
      return (
        <button
          key={slotKey}
          type="button"
          className={`gd-equip-slot ${sizeClass} ${rarityClass(slot?.rarity)} ${
            slot?.item_id ? "filled" : "empty"
          } ${isSelected ? "selected" : ""}`}
          title={slot?.display_name ?? `${placeholder} (Empty)`}
          onMouseEnter={() => {
            if (slot) {
              const next = fromEquippedSlot(slot);
              if (next) setInspected(next);
            }
          }}
          onClick={() => {
            if (slot) {
              const next = fromEquippedSlot(slot);
              if (next) setInspected(next);
            }
          }}
        >
          {slot?.icon_data_url ? (
            <img src={slot.icon_data_url} alt={slot.display_name ?? placeholder} draggable={false} />
          ) : (
            <span className="gd-equip-placeholder">{placeholder}</span>
          )}
          {slot?.component_name && <span className="gd-equip-gem" title={slot.component_name} />}
        </button>
      );
    },
    [slotMap, inspected],
  );

  const handleRenameSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!overview || gameRunning) return;
    const trimmed = nameInput.trim();
    if (!trimmed || trimmed === overview.name) {
      setEditingName(false);
      return;
    }
    await onRename(trimmed);
    setEditingName(false);
  };

  if (loading) {
    return (
      <div className="panel-card">
        <p style={{ color: "var(--text-muted)", margin: 0 }}>
          Loading equipped items, character stats, inventory bags, and item icons from your local Grim Dawn archives…
        </p>
      </div>
    );
  }

  if (error || !overview) {
    return <div className="banner error">{error ?? "Unable to load character equipment."}</div>;
  }

  const mainHandKey = weaponSet === 1 ? "Weapon 1 Main" : "Weapon 2 Main";
  const offHandKey = weaponSet === 1 ? "Weapon 1 Off" : "Weapon 2 Off";
  const mainBag = inventory?.bags[0] ?? null;
  const extraBags = inventory ? inventory.bags.slice(1) : [];
  const activeExtraBag = extraBags.find((b) => b.sack_index === extraBagIndex) ?? extraBags[0] ?? null;

  return (
    <div className="gd-character-screen">
      <div className="gd-sheet-top">
        <div className="gd-paperdoll-frame">
          <div className="gd-paperdoll-col">
            {renderPaperdollSlot(mainHandKey, "slot-weapon", `Main ${weaponSet === 1 ? "I" : "II"}`)}
            {renderPaperdollSlot("Chest", "slot-chest", "Chest")}
            {renderPaperdollSlot("Legs", "slot-legs", "Legs")}
          </div>

          <div className="gd-paperdoll-center">
            <div className="gd-paperdoll-head-row">
              <div className="gd-paperdoll-mini-stack">
                <button
                  type="button"
                  className="gd-weapon-swap-btn"
                  title={`Switch previewed weapon set (currently Set ${weaponSet === 1 ? "I" : "II"})`}
                  onClick={() => setWeaponSet((prev) => (prev === 1 ? 2 : 1))}
                >
                  <span className="gd-weapon-swap-arrows">⇄</span>
                  <span className="gd-weapon-swap-num">{weaponSet === 1 ? "I" : "II"}</span>
                </button>
                {renderPaperdollSlot("Ring Left", "slot-small", "Ring")}
              </div>

              {renderPaperdollSlot("Head", "slot-head", "Head")}

              <div className="gd-paperdoll-mini-stack">
                {renderPaperdollSlot("Amulet", "slot-small", "Amulet")}
                {renderPaperdollSlot("Ring Right", "slot-small", "Ring")}
              </div>
            </div>

            <Character3DViewer
              characterSha={characterSha}
              weaponSet={weaponSet}
              embedded
              database={database}
              masteryIndices={masteryIndices}
              className={overview.class_name}
              characterName={overview.name}
            />

            <div className="gd-paperdoll-belt-row">
              {renderPaperdollSlot("Relic", "slot-small", "Relic")}
              {renderPaperdollSlot("Waist", "slot-belt", "Waist")}
              {renderPaperdollSlot("Medal", "slot-small", "Medal")}
            </div>
          </div>

          <div className="gd-paperdoll-col">
            {renderPaperdollSlot(offHandKey, "slot-weapon", `Off ${weaponSet === 1 ? "I" : "II"}`)}
            {renderPaperdollSlot("Shoulders", "slot-square", "Shoulders")}
            {renderPaperdollSlot("Hands", "slot-square", "Hands")}
            {renderPaperdollSlot("Feet", "slot-square", "Feet")}
          </div>
        </div>

        <div className="gd-sheet-right">
          <div className="gd-stats-sheet">
            <div className="gd-stats-header">
              {!editingName ? (
                <>
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                    <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0 }}>
                      <MasteryIcons
                        database={database}
                        masteryIndices={masteryIndices}
                        size={32}
                      />
                      <h2 className="gd-char-name">{overview.name}</h2>
                    </div>
                    <div className="btn-row" style={{ gap: 5 }}>
                      <button
                        type="button"
                        className="gd-mini-btn"
                        disabled={gameRunning}
                        title={gameRunning ? "Close Grim Dawn before renaming" : "Rename character"}
                        onClick={() => {
                          setNameInput(overview.name);
                          setEditingName(true);
                        }}
                      >
                        Rename…
                      </button>
                      <button
                        type="button"
                        className="gd-mini-btn"
                        disabled={gameRunning}
                        title={gameRunning ? "Close Grim Dawn before cloning" : "Clone into a new character"}
                        onClick={onOpenClone}
                      >
                        Clone…
                      </button>
                    </div>
                  </div>
                  <div className="gd-char-subtitle">
                    <span>
                      Level {overview.level} {overview.class_name}
                    </span>
                    {saveFormatLabel && (
                      <span
                        className="badge"
                        title={
                          blockVersions
                            ? `Save file versions: ${blockVersions}`
                            : `Save format: ${saveFormatLabel}`
                        }
                      >
                        Save {saveFormatLabel}
                      </span>
                    )}
                    {overview.hardcore && <span className="badge err">Hardcore</span>}
                  </div>
                </>
              ) : (
                <form
                  onSubmit={(e) => void handleRenameSubmit(e)}
                  style={{ display: "flex", flexDirection: "column", gap: 6 }}
                >
                  <div style={{ display: "flex", gap: 6 }}>
                    <input
                      type="text"
                      value={nameInput}
                      maxLength={32}
                      style={{ flex: 1 }}
                      onChange={(e) => setNameInput(e.target.value)}
                      placeholder="New character name"
                      autoFocus
                    />
                    <button
                      type="submit"
                      className="primary"
                      disabled={
                        gameRunning ||
                        renaming ||
                        !nameInput.trim() ||
                        nameInput.trim() === overview.name
                      }
                    >
                      {renaming ? "…" : "Save"}
                    </button>
                    <button
                      type="button"
                      onClick={() => setEditingName(false)}
                      disabled={renaming}
                    >
                      Cancel
                    </button>
                  </div>
                  <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
                    Backs up <code>player.gdc</code> and renames the character folder automatically.
                  </span>
                </form>
              )}
            </div>

            <div className="gd-stat-section">
              <div className="gd-stat-heading">Attributes</div>
              <div className="gd-stat-row">
                <span>Physique</span>
                <strong>{sheet ? sheet.physique : overview.physique}</strong>
              </div>
              <div className="gd-stat-row">
                <span>Cunning</span>
                <strong>{sheet ? sheet.cunning : overview.cunning}</strong>
              </div>
              <div className="gd-stat-row">
                <span>Spirit</span>
                <strong>{sheet ? sheet.spirit : overview.spirit}</strong>
              </div>
              <div className="gd-stat-row">
                <span>Health</span>
                <strong>{(sheet ? sheet.health : overview.health).toLocaleString()}</strong>
              </div>
              <div className="gd-stat-row">
                <span>Energy</span>
                <strong>{(sheet ? sheet.energy : overview.energy).toLocaleString()}</strong>
              </div>
            </div>

            <div className="gd-stat-section">
              <div className="gd-stat-heading">Combat Stats</div>
              <div className="gd-stat-row">
                <span>Offensive Ability</span>
                <strong>{sheet ? sheet.offensive_ability : "—"}</strong>
              </div>
              <div className="gd-stat-row">
                <span>Defensive Ability</span>
                <strong>{sheet ? sheet.defensive_ability : "—"}</strong>
              </div>
              <div className="gd-stat-row">
                <span>Armor Rating</span>
                <strong>{overview.total_armor.toLocaleString()}</strong>
              </div>
            </div>

            <div className="gd-stat-section">
              <div className="gd-stat-heading">Resistances ({overview.difficulty})</div>
              <div className="gd-resist-grid">
                {RESIST_ROWS.flat().map((def) => {
                  const res = resistMap.get(def.key);
                  const val = res ? res.effective : 0;
                  const valClass =
                    res && res.effective >= res.cap
                      ? "capped"
                      : val < 0
                        ? "negative"
                        : "";
                  const title = res
                    ? `${def.key}: ${res.effective}% (uncapped ${res.uncapped}%, cap ${res.cap}%${
                        res.overcap > 0 ? `, +${res.overcap}% overcap` : ""
                      })`
                    : `${def.key}: 0%`;
                  return (
                    <div key={def.key} className="gd-resist-cell" title={title}>
                      <span className="gd-resist-icon" style={{ color: def.color }}>
                        {def.icon}
                      </span>
                      <span className={`gd-resist-val ${valClass}`}>{val}%</span>
                    </div>
                  );
                })}
              </div>
            </div>

            <div className="gd-iron-strip">
              {!editingCurrency ? (
                <>
                  <span title="Iron Bits">🪙 {overview.money.toLocaleString()}</span>
                  <button
                    type="button"
                    className="gd-mini-btn"
                    disabled={gameRunning}
                    title={gameRunning ? "Close Grim Dawn before editing Iron Bits" : "Edit Iron Bits & Tributes"}
                    onClick={() => {
                      setMoneyInput(overview.money);
                      setTributesInput(overview.tributes);
                      setEditingCurrency(true);
                    }}
                  >
                    Edit Bits
                  </button>
                  <span>⏱ {formatPlayTime(overview.play_time_seconds)}</span>
                  <span>☠ {overview.deaths}</span>
                  <span>⚔ {overview.kills.toLocaleString()}</span>
                </>
              ) : (
                <form
                  onSubmit={async (e) => {
                    e.preventDefault();
                    if (gameRunning || savingCurrency) return;
                    setSavingCurrency(true);
                    try {
                      await onUpdateCurrency(
                        Math.max(0, Math.min(2_000_000_000, Math.round(moneyInput))),
                        Math.max(0, Math.min(999_999, Math.round(tributesInput))),
                      );
                      setEditingCurrency(false);
                    } finally {
                      setSavingCurrency(false);
                    }
                  }}
                  style={{ display: "flex", flexDirection: "column", gap: 6, width: "100%" }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                    <label style={{ fontSize: 11, color: "var(--text-muted)" }}>Iron Bits:</label>
                    <input
                      type="number"
                      min={0}
                      max={2000000000}
                      value={moneyInput}
                      onChange={(e) => setMoneyInput(Number(e.target.value) || 0)}
                      style={{ width: 115 }}
                      autoFocus
                    />
                    <button
                      type="button"
                      className="gd-mini-btn"
                      onClick={() => setMoneyInput((v) => Math.min(2_000_000_000, v + 100_000))}
                    >
                      +100k
                    </button>
                    <button
                      type="button"
                      className="gd-mini-btn"
                      onClick={() => setMoneyInput((v) => Math.min(2_000_000_000, v + 1_000_000))}
                    >
                      +1M
                    </button>
                  </div>
                  <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                    <label style={{ fontSize: 11, color: "var(--text-muted)" }}>Tributes:</label>
                    <input
                      type="number"
                      min={0}
                      max={999999}
                      value={tributesInput}
                      onChange={(e) => setTributesInput(Number(e.target.value) || 0)}
                      style={{ width: 85 }}
                    />
                    <button
                      type="submit"
                      className="primary gd-mini-btn"
                      disabled={gameRunning || savingCurrency}
                    >
                      {savingCurrency ? "…" : "Save"}
                    </button>
                    <button
                      type="button"
                      className="gd-mini-btn"
                      disabled={savingCurrency}
                      onClick={() => setEditingCurrency(false)}
                    >
                      Cancel
                    </button>
                  </div>
                </form>
              )}
            </div>
          </div>

          <div className="inspector-card gd-item-inspector">
            {inspected ? (
              <>
                <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                  {inspected.icon_data_url && (
                    <img
                      src={inspected.icon_data_url}
                      alt=""
                      className="skill-inspector-icon"
                      style={{ objectFit: "contain", background: "#101218" }}
                    />
                  )}
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                      {inspected.slotLabel}
                    </div>
                    <h3 style={{ margin: 0 }}>{inspected.display_name}</h3>
                  </div>
                </div>
                <div className="badge-row" style={{ marginTop: 0 }}>
                  {inspected.rarity && <span className="badge gold">{inspected.rarity}</span>}
                  {inspected.level_req > 0 && (
                    <span className="badge">Req Lv {inspected.level_req}</span>
                  )}
                  {inspected.armor > 0 && (
                    <span className="badge ok">{inspected.armor} Armor</span>
                  )}
                  {inspected.stack_count && inspected.stack_count > 1 && (
                    <span className="badge">Stack ×{inspected.stack_count}</span>
                  )}
                  {inspected.set_name && (
                    <span className="badge gold">Set: {inspected.set_name}</span>
                  )}
                </div>
                {inspected.component_name && (
                  <div style={{ fontSize: 12, color: "var(--gold)" }}>
                    Component: {inspected.component_name}
                  </div>
                )}
                {inspected.augment_name && (
                  <div style={{ fontSize: 12, color: "var(--ok)" }}>
                    Augment: {inspected.augment_name}
                  </div>
                )}
                {inspected.stats && (
                  <div className="gd-item-stat-lines">
                    {inspected.stats.physique !== 0 && (
                      <div>+{inspected.stats.physique} Physique</div>
                    )}
                    {inspected.stats.cunning !== 0 && (
                      <div>+{inspected.stats.cunning} Cunning</div>
                    )}
                    {inspected.stats.spirit !== 0 && <div>+{inspected.stats.spirit} Spirit</div>}
                    {inspected.stats.health !== 0 && <div>+{inspected.stats.health} Health</div>}
                    {inspected.stats.offensive_ability !== 0 && (
                      <div>+{inspected.stats.offensive_ability} Offensive Ability</div>
                    )}
                    {inspected.stats.defensive_ability !== 0 && (
                      <div>+{inspected.stats.defensive_ability} Defensive Ability</div>
                    )}
                    {Object.entries(inspected.stats.resistances).map(([k, v]) => (
                      <div key={k}>
                        {v > 0 ? `+${v}%` : `${v}%`} {k} Resistance
                      </div>
                    ))}
                    {Object.entries(inspected.stats.damage_bonuses_pct).map(([k, v]) => (
                      <div key={k}>
                        +{v}% {k} Damage
                      </div>
                    ))}
                  </div>
                )}
              </>
            ) : (
              <p className="inspector-desc">
                Hover or click any equipped item or backpack item to inspect its stats.
              </p>
            )}
          </div>
        </div>
      </div>

      {inventory && (
        <div className="gd-bags-bar panel-card">
          <div className="gd-bags-header">
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <strong style={{ color: "var(--gold)" }}>Inventory Bags</strong>
              <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                Hover items to inspect · Open Inventory &amp; Stash to craft, remove, or transfer items across characters &amp; stashes
              </span>
            </div>
            <div className="btn-row">
              {mainBag && (
                <button
                  type="button"
                  disabled={gameRunning || crafting}
                  title={gameRunning ? "Close Grim Dawn before crafting" : "Craft an item into Main Backpack"}
                  onClick={() => setCraftOpen(true)}
                >
                  + Craft Gear…
                </button>
              )}
              <button type="button" className="primary" onClick={onOpenInventoryTab}>
                Manage Inventory, Craft &amp; Transfer…
              </button>
            </div>
          </div>
          <div className="gd-bags-layout">
            {mainBag && (
              <div>
                <div className="gd-bag-caption">
                  {mainBag.label} ({mainBag.items.length} items)
                </div>
                <ItemGrid
                  width={mainBag.width}
                  height={mainBag.height}
                  items={mainBag.items}
                  cellSize={34}
                  onHover={(it) => setInspected(fromGridItem(mainBag.label, it))}
                  onSelect={(it) => setInspected(fromGridItem(mainBag.label, it))}
                />
              </div>
            )}
            {extraBags.length > 0 && activeExtraBag && (
              <div>
                <div className="gd-bag-caption" style={{ display: "flex", gap: 6, alignItems: "center" }}>
                  <span>Extra Bags:</span>
                  {extraBags.map((b) => (
                    <button
                      key={b.sack_index}
                      type="button"
                      className={`gd-mini-btn ${b.sack_index === activeExtraBag.sack_index ? "active" : ""}`}
                      onClick={() => setExtraBagIndex(b.sack_index)}
                    >
                      {b.label} ({b.items.length})
                    </button>
                  ))}
                </div>
                <ItemGrid
                  width={activeExtraBag.width}
                  height={activeExtraBag.height}
                  items={activeExtraBag.items}
                  cellSize={34}
                  onHover={(it) => setInspected(fromGridItem(activeExtraBag.label, it))}
                  onSelect={(it) => setInspected(fromGridItem(activeExtraBag.label, it))}
                />
              </div>
            )}
          </div>
        </div>
      )}
      {craftOpen && inventory && mainBag && (
        <CraftItemModal
          destination={
            {
              kind: "character_bag",
              save_path: inventory.save_path,
              sack_index: mainBag.sack_index,
            } as ContainerRef
          }
          destinationLabel={`${overview.name} — ${mainBag.label}`}
          gameRunning={gameRunning}
          crafting={crafting}
          onCraft={async (req: CraftItemRequest) => {
            setCrafting(true);
            try {
              const payload = await api.craftInventoryItem(
                {
                  kind: "character_bag",
                  save_path: inventory.save_path,
                  sack_index: mainBag.sack_index,
                },
                req,
              );
              setCraftOpen(false);
              onInventoryMutated(payload.refreshed_loaded, payload.result.message);
            } catch (err) {
              setError(String(err));
            } finally {
              setCrafting(false);
            }
          }}
          onClose={() => setCraftOpen(false)}
        />
      )}
    </div>
  );
}
