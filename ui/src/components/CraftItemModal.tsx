import { useEffect, useState } from "react";
import { api } from "../api";
import type { AffixOption, ContainerRef, CraftItemRequest, ItemEntry } from "../types";

interface CraftItemModalProps {
  destination: ContainerRef;
  destinationLabel: string;
  gameRunning: boolean;
  crafting: boolean;
  onCraft: (req: CraftItemRequest) => Promise<void>;
  onClose: () => void;
}

const SLOTS = [
  "",
  "Head",
  "Shoulders",
  "Chest",
  "Hands",
  "Legs",
  "Feet",
  "Waist",
  "Amulet",
  "Ring",
  "Medal",
  "Relic",
  "Weapon 1H",
  "Weapon 2H",
  "Shield",
  "Off-Hand",
  "Component",
  "Augment",
  "Consumable",
  "Blueprint",
  "Other",
];

const RARITIES = ["", "Legendary", "Epic", "Rare", "Magical", "Common", "Quest"];

export function CraftItemModal({
  destinationLabel,
  gameRunning,
  crafting,
  onCraft,
  onClose,
}: CraftItemModalProps) {
  const [query, setQuery] = useState("");
  const [slot, setSlot] = useState("");
  const [rarity, setRarity] = useState("");
  const [items, setItems] = useState<ItemEntry[]>([]);
  const [total, setTotal] = useState(0);
  const [selectedItem, setSelectedItem] = useState<ItemEntry | null>(null);

  const [prefixQuery, setPrefixQuery] = useState("");
  const [prefixes, setPrefixes] = useState<AffixOption[]>([]);
  const [prefixId, setPrefixId] = useState("");

  const [suffixQuery, setSuffixQuery] = useState("");
  const [suffixes, setSuffixes] = useState<AffixOption[]>([]);
  const [suffixId, setSuffixId] = useState("");

  const [compQuery, setCompQuery] = useState("");
  const [components, setComponents] = useState<ItemEntry[]>([]);
  const [componentId, setComponentId] = useState("");

  const [augQuery, setAugQuery] = useState("");
  const [augments, setAugments] = useState<ItemEntry[]>([]);
  const [augmentId, setAugmentId] = useState("");

  const [stackCount, setStackCount] = useState(1);

  useEffect(() => {
    let cancelled = false;
    api
      .queryItems({ query, slot: slot || undefined, rarity: rarity || undefined, limit: 40 })
      .then((res) => {
        if (cancelled) return;
        setItems(res.items);
        setTotal(res.total);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [query, slot, rarity]);

  useEffect(() => {
    let cancelled = false;
    api
      .queryAffixes({ kind: "prefix", query: prefixQuery, limit: 40 })
      .then((res) => {
        if (!cancelled) setPrefixes(res);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [prefixQuery]);

  useEffect(() => {
    let cancelled = false;
    api
      .queryAffixes({ kind: "suffix", query: suffixQuery, limit: 40 })
      .then((res) => {
        if (!cancelled) setSuffixes(res);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [suffixQuery]);

  useEffect(() => {
    let cancelled = false;
    api
      .queryItems({ query: compQuery, slot: "Component", limit: 40 })
      .then((res) => {
        if (!cancelled) setComponents(res.items);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [compQuery]);

  useEffect(() => {
    let cancelled = false;
    api
      .queryItems({ query: augQuery, slot: "Augment", limit: 40 })
      .then((res) => {
        if (!cancelled) setAugments(res.items);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [augQuery]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedItem || gameRunning || crafting) return;
    await onCraft({
      item_id: selectedItem.id,
      prefix_id: prefixId || null,
      suffix_id: suffixId || null,
      component_id: componentId || null,
      augment_id: augmentId || null,
      stack_count: Math.max(1, Math.min(1000, stackCount || 1)),
      seed: null,
    });
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal craft-modal" onClick={(e) => e.stopPropagation()}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <h3>Craft Item into {destinationLabel}</h3>
          <button type="button" onClick={onClose} disabled={crafting}>
            Close
          </button>
        </div>

        {gameRunning && (
          <div className="banner error" style={{ marginBottom: 0 }}>
            <span>Close Grim Dawn before crafting items into a save or stash file.</span>
          </div>
        )}

        <form onSubmit={(e) => void handleSubmit(e)} style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          <div className="btn-row">
            <input
              type="text"
              placeholder="Search base item (e.g. Mythical, Sword, Potion)…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              style={{ flex: 1, minWidth: 200 }}
              autoFocus
            />
            <select value={slot} onChange={(e) => setSlot(e.target.value)}>
              {SLOTS.map((s) => (
                <option key={s || "all"} value={s}>
                  {s || "All Slots"}
                </option>
              ))}
            </select>
            <select value={rarity} onChange={(e) => setRarity(e.target.value)}>
              {RARITIES.map((r) => (
                <option key={r || "all"} value={r}>
                  {r || "All Rarities"}
                </option>
              ))}
            </select>
          </div>

          <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
            Showing {items.length} of {total.toLocaleString()} matching local items — click one to select:
          </div>

          <div className="craft-item-list">
            {items.map((item) => {
              const active = selectedItem?.id === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  className={`craft-item-row ${active ? "active" : ""}`}
                  onClick={() => setSelectedItem(item)}
                >
                  <span style={{ display: "flex", alignItems: "center", gap: 8, fontWeight: 600 }}>
                    {item.icon_data_url && (
                      <img
                        src={item.icon_data_url}
                        alt=""
                        style={{
                          width: 24,
                          height: 24,
                          objectFit: "contain",
                          background: "#101218",
                          borderRadius: 4,
                          flexShrink: 0,
                        }}
                      />
                    )}
                    <span>{item.name}</span>
                  </span>
                  <span className="badge-row" style={{ marginTop: 0 }}>
                    <span className="badge">{item.slot}</span>
                    <span className="badge gold">{item.rarity}</span>
                    {item.level_req > 0 && <span className="badge">Lv {item.level_req}</span>}
                    {item.stats.armor > 0 && <span className="badge ok">{item.stats.armor} Arm</span>}
                  </span>
                </button>
              );
            })}
          </div>

          <div className="craft-options-grid">
            <div className="craft-option-box">
              <label>Optional Prefix</label>
              <input
                type="text"
                placeholder="Filter prefixes…"
                value={prefixQuery}
                onChange={(e) => setPrefixQuery(e.target.value)}
              />
              <select value={prefixId} onChange={(e) => setPrefixId(e.target.value)}>
                <option value="">None</option>
                {prefixes.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
            </div>

            <div className="craft-option-box">
              <label>Optional Suffix</label>
              <input
                type="text"
                placeholder="Filter suffixes…"
                value={suffixQuery}
                onChange={(e) => setSuffixQuery(e.target.value)}
              />
              <select value={suffixId} onChange={(e) => setSuffixId(e.target.value)}>
                <option value="">None</option>
                {suffixes.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name}
                  </option>
                ))}
              </select>
            </div>

            <div className="craft-option-box">
              <label>Optional Component</label>
              <input
                type="text"
                placeholder="Filter components…"
                value={compQuery}
                onChange={(e) => setCompQuery(e.target.value)}
              />
              <select value={componentId} onChange={(e) => setComponentId(e.target.value)}>
                <option value="">None</option>
                {components.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </div>

            <div className="craft-option-box">
              <label>Optional Augment</label>
              <input
                type="text"
                placeholder="Filter augments…"
                value={augQuery}
                onChange={(e) => setAugQuery(e.target.value)}
              />
              <select value={augmentId} onChange={(e) => setAugmentId(e.target.value)}>
                <option value="">None</option>
                {augments.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div
            style={{
              display: "flex",
              justifyContent: "space-between",
              alignItems: "center",
              flexWrap: "wrap",
              gap: 10,
              borderTop: "1px solid var(--border)",
              paddingTop: 12,
            }}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <label style={{ fontSize: 12.5, color: "var(--text-muted)" }}>Stack Count:</label>
              <input
                type="number"
                min={1}
                max={1000}
                value={stackCount}
                onChange={(e) => setStackCount(Number(e.target.value) || 1)}
                style={{ width: 84 }}
              />
              {selectedItem && (
                <span style={{ fontSize: 12.5, color: "var(--gold)" }}>
                  Selected: <strong>{selectedItem.name}</strong>
                </span>
              )}
            </div>
            <div className="btn-row">
              <button type="button" onClick={onClose} disabled={crafting}>
                Cancel
              </button>
              <button
                type="submit"
                className="primary"
                disabled={!selectedItem || gameRunning || crafting}
              >
                {crafting ? "Crafting…" : "Craft & Place Item"}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}
