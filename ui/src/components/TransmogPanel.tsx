import { useEffect, useMemo, useState } from "react";
import { api } from "../api";
import type {
  ApplyResultPayload,
  CharacterEquipmentOverview,
  EquippedSlotView,
  GameDatabase,
  TransmogCatalogItem,
} from "../types";
import { Character3DViewer } from "./Character3DViewer";
import { rarityClass } from "./ItemGrid";

interface TransmogPanelProps {
  database?: GameDatabase | null;
  masteryIndices?: number[];
  characterSha: string;
  gameRunning: boolean;
  onApplied: (result: ApplyResultPayload, message: string) => void;
}

const ARMOR_SLOTS = ["Head", "Shoulders", "Chest", "Hands", "Legs", "Feet"] as const;
const RARITIES = ["", "Legendary", "Epic", "Rare", "Magical", "Common"];
const PAGE_SIZE = 36;

export function TransmogPanel({
  database = null,
  masteryIndices,
  characterSha,
  gameRunning,
  onApplied,
}: TransmogPanelProps) {
  const [overview, setOverview] = useState<CharacterEquipmentOverview | null>(null);
  const [weaponSet, setWeaponSet] = useState<1 | 2>(1);
  const [selectedSlot, setSelectedSlot] = useState<string>("Head");
  const [staged, setStaged] = useState<Record<string, string | null>>({});
  const [stagedNames, setStagedNames] = useState<Record<string, string>>({});

  const [query, setQuery] = useState("");
  const [rarity, setRarity] = useState("");
  const [unlockedFilter, setUnlockedFilter] = useState<"all" | "unlocked" | "locked">("all");
  const [page, setPage] = useState(0);
  const [catalog, setCatalog] = useState<TransmogCatalogItem[]>([]);
  const [total, setTotal] = useState(0);
  const [unlockedInSlot, setUnlockedInSlot] = useState(0);
  const [loadingCatalog, setLoadingCatalog] = useState(false);

  const [applying, setApplying] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .getCharacterEquipment()
      .then((res) => {
        if (cancelled) return;
        setOverview(res);
        setWeaponSet(res.use_alternate_weapons ? 2 : 1);
        setStaged({});
        setStagedNames({});
        setError(null);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, [characterSha]);

  useEffect(() => {
    setPage(0);
  }, [selectedSlot, query, rarity, unlockedFilter]);

  useEffect(() => {
    let cancelled = false;
    setLoadingCatalog(true);
    api
      .queryTransmogs({
        slot: selectedSlot,
        query,
        rarity: rarity || undefined,
        unlockedFilter,
        limit: PAGE_SIZE,
        offset: page * PAGE_SIZE,
      })
      .then((res) => {
        if (cancelled) return;
        setCatalog(res.items);
        setTotal(res.total);
        setUnlockedInSlot(res.unlocked_in_slot);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      })
      .finally(() => {
        if (!cancelled) setLoadingCatalog(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedSlot, query, rarity, unlockedFilter, page, characterSha]);

  const slotMap = useMemo(() => {
    const map = new Map<string, EquippedSlotView>();
    if (overview) {
      for (const s of overview.slots) map.set(s.slot, s);
    }
    return map;
  }, [overview]);

  const transmogSlots = useMemo(() => {
    const mainKey = weaponSet === 1 ? "Weapon 1 Main" : "Weapon 2 Main";
    const offKey = weaponSet === 1 ? "Weapon 1 Off" : "Weapon 2 Off";
    return [...ARMOR_SLOTS, mainKey, offKey];
  }, [weaponSet]);

  const activeSlotView = slotMap.get(selectedSlot) ?? null;
  const pendingCount = Object.keys(staged).length;

  const selectPreview = (slotKey: string, transmuteId: string | null, label: string) => {
    const slot = slotMap.get(slotKey);
    if (!slot || !slot.item_id) return;
    const currentId = slot.transmute_id ?? null;
    if (transmuteId === currentId) {
      setStaged((prev) => {
        const next = { ...prev };
        delete next[slotKey];
        return next;
      });
      setStagedNames((prev) => {
        const next = { ...prev };
        delete next[slotKey];
        return next;
      });
      return;
    }
    setStaged((prev) => ({ ...prev, [slotKey]: transmuteId }));
    setStagedNames((prev) => ({ ...prev, [slotKey]: label }));
  };

  const handleApply = async () => {
    if (pendingCount === 0 || gameRunning || applying) return;
    setApplying(true);
    setError(null);
    try {
      const result = await api.applyTransmogs(staged);
      setStaged({});
      setStagedNames({});
      onApplied(
        result,
        `Applied transmog changes to ${pendingCount} slot(s). Pre-edit backup saved (${result.backup.id}).`,
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setApplying(false);
    }
  };

  const effectiveIdForSelected =
    selectedSlot in staged
      ? staged[selectedSlot]
      : (activeSlotView?.transmute_id ?? null);

  return (
    <div className="transmog-layout">
      <div className="panel-card transmog-left">
        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            gap: 8,
            flexWrap: "wrap",
          }}
        >
          <strong style={{ color: "var(--gold)" }}>Live 3D Transmog Preview</strong>
          <div className="btn-row" style={{ gap: 6 }}>
            <button
              type="button"
              className="gd-mini-btn"
              onClick={() => {
                const nextSet: 1 | 2 = weaponSet === 1 ? 2 : 1;
                setWeaponSet(nextSet);
                if (selectedSlot.startsWith("Weapon ")) {
                  setSelectedSlot(
                    selectedSlot.endsWith("Main")
                      ? `Weapon ${nextSet} Main`
                      : `Weapon ${nextSet} Off`,
                  );
                }
              }}
            >
              Weapon Set: {weaponSet === 1 ? "I" : "II"} ⇄
            </button>
            <button
              type="button"
              className="gd-mini-btn"
              disabled={pendingCount === 0}
              onClick={() => {
                setStaged({});
                setStagedNames({});
              }}
            >
              Reset Preview
            </button>
          </div>
        </div>

        <div className="transmog-3d-box">
          <Character3DViewer
            characterSha={characterSha}
            weaponSet={weaponSet}
            transmuteOverrides={pendingCount > 0 ? staged : undefined}
            embedded
            database={database}
            masteryIndices={masteryIndices}
            className={overview?.class_name}
            characterName={overview?.name}
          />
        </div>

        <div className="transmog-slot-list">
          {transmogSlots.map((slotKey) => {
            const slot = slotMap.get(slotKey);
            const hasItem = Boolean(slot?.item_id);
            const isActive = selectedSlot === slotKey;
            const hasPending = slotKey in staged;
            const shownIllusion = hasPending
              ? stagedNames[slotKey]
              : (slot?.transmute_name ?? null);

            return (
              <button
                key={slotKey}
                type="button"
                className={`transmog-slot-row ${isActive ? "active" : ""} ${
                  hasPending ? "pending" : ""
                }`}
                onClick={() => setSelectedSlot(slotKey)}
              >
                <div className="transmog-slot-main">
                  <span className="transmog-slot-label">{slotKey}</span>
                  <span className="transmog-slot-item">
                    {hasItem ? slot?.display_name : "Empty (equip an item to transmog)"}
                  </span>
                </div>
                <div className="transmog-slot-meta">
                  {hasPending ? (
                    <span className="badge gold">Preview: {shownIllusion}</span>
                  ) : shownIllusion ? (
                    <span className="badge ok">Illusion: {shownIllusion}</span>
                  ) : hasItem ? (
                    <span className="badge">Original</span>
                  ) : (
                    <span className="badge">Empty</span>
                  )}
                </div>
              </button>
            );
          })}
        </div>

        <div className="transmog-apply-bar">
          <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
            {pendingCount > 0
              ? `${pendingCount} slot(s) staged — works with both unlocked & locked illusions.`
              : "Click any illusion on the right to preview it live on your 3D character."}
          </span>
          <button
            type="button"
            className="primary"
            disabled={pendingCount === 0 || gameRunning || applying}
            title={
              gameRunning
                ? "Close Grim Dawn before applying transmogs"
                : "Write staged transmogs to player.gdc (automatic backup first)"
            }
            onClick={() => void handleApply()}
          >
            {applying
              ? "Applying…"
              : gameRunning
                ? "Close Grim Dawn to Apply"
                : `Apply Transmogs (${pendingCount})`}
          </button>
        </div>
      </div>

      <div className="panel-card transmog-right">
        {error && <div className="banner error">{error}</div>}

        <div className="transmog-browser-head">
          <div>
            <h3 style={{ margin: 0, color: "var(--gold)" }}>
              {selectedSlot} Illusions
            </h3>
            <div style={{ fontSize: 12, color: "var(--text-muted)", marginTop: 2 }}>
              {total.toLocaleString()} matching appearances ({unlockedInSlot.toLocaleString()}{" "}
              unlocked in your Illusionist) — you can preview &amp; apply any illusion, even locked
              ones.
            </div>
          </div>

          {activeSlotView?.item_id && (
            <button
              type="button"
              disabled={effectiveIdForSelected === null}
              onClick={() => selectPreview(selectedSlot, null, "Original")}
            >
              Restore Original Appearance
            </button>
          )}
        </div>

        {!activeSlotView?.item_id && (
          <div className="banner warn" style={{ marginBottom: 0 }}>
            <span>
              <strong>{selectedSlot}</strong> currently has no equipped item. You can browse
              appearances below, or select an equipped slot on the left to preview &amp; apply.
            </span>
          </div>
        )}

        <div className="btn-row" style={{ alignItems: "center" }}>
          <input
            type="text"
            placeholder={`Search ${selectedSlot} appearances…`}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            style={{ flex: 1, minWidth: 180 }}
          />
          <select value={rarity} onChange={(e) => setRarity(e.target.value)}>
            {RARITIES.map((r) => (
              <option key={r || "all"} value={r}>
                {r || "All Rarities"}
              </option>
            ))}
          </select>
          <div className="mode-toggle" role="group" aria-label="Unlock status filter">
            {(
              [
                ["all", "All"],
                ["unlocked", "Unlocked"],
                ["locked", "Locked"],
              ] as const
            ).map(([val, label]) => (
              <button
                key={val}
                type="button"
                className={`mode-toggle-btn ${unlockedFilter === val ? "active" : ""}`}
                onClick={() => setUnlockedFilter(val)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        {loadingCatalog ? (
          <div style={{ padding: 24, color: "var(--text-muted)" }}>
            Loading {selectedSlot} appearances and icons…
          </div>
        ) : (
          <div className="transmog-grid">
            {catalog.map((item) => {
              const isSelected = effectiveIdForSelected === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  className={`transmog-card ${rarityClass(item.rarity)} ${
                    isSelected ? "selected" : ""
                  }`}
                  disabled={!activeSlotView?.item_id}
                  title={
                    activeSlotView?.item_id
                      ? `Preview "${item.name}" on ${selectedSlot}`
                      : "Equip an item in this slot first"
                  }
                  onClick={() => selectPreview(selectedSlot, item.id, item.name)}
                >
                  <div className="transmog-card-icon">
                    {item.icon_data_url ? (
                      <img src={item.icon_data_url} alt={item.name} draggable={false} />
                    ) : (
                      <span>{item.slot}</span>
                    )}
                  </div>
                  <div className="transmog-card-body">
                    <div className="transmog-card-name">{item.name}</div>
                    <div className="badge-row" style={{ marginTop: 4 }}>
                      <span className="badge gold">{item.rarity}</span>
                      <span className={`badge ${item.unlocked ? "ok" : ""}`}>
                        {item.unlocked ? "Unlocked" : "Locked"}
                      </span>
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        )}

        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            marginTop: "auto",
            paddingTop: 8,
            borderTop: "1px solid var(--border)",
          }}
        >
          <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
            Page {page + 1} of {Math.max(1, Math.ceil(total / PAGE_SIZE))}
          </span>
          <div className="btn-row">
            <button
              type="button"
              disabled={page === 0}
              onClick={() => setPage((p) => Math.max(0, p - 1))}
            >
              Previous
            </button>
            <button
              type="button"
              disabled={(page + 1) * PAGE_SIZE >= total}
              onClick={() => setPage((p) => p + 1)}
            >
              Next
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
