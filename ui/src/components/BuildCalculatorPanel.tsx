import { useEffect, useState } from "react";
import { api } from "../api";
import type {
  BuildInput,
  CalculatedBuild,
  Difficulty,
  ItemEntry,
  RespecDraft,
} from "../types";

const EQUIP_SLOTS = [
  "Head",
  "Amulet",
  "Chest",
  "Legs",
  "Feet",
  "Hands",
  "Ring Right",
  "Ring Left",
  "Waist",
  "Shoulders",
  "Medal",
  "Relic",
  "Main Hand",
  "Off Hand",
];

interface BuildCalculatorPanelProps {
  loadedCharacterName: string | null;
  currentDraft: RespecDraft | null;
}

export function BuildCalculatorPanel({
  loadedCharacterName,
  currentDraft,
}: BuildCalculatorPanelProps) {
  const [buildInput, setBuildInput] = useState<BuildInput>({
    level: 100,
    difficulty: "ultimate",
    draft: currentDraft ?? {
      selected_masteries: [],
      skill_ranks: {},
      devotion_stars: [],
      physique_points: 0,
      cunning_points: 0,
      spirit_points: 0,
    },
    equipped_items: {},
  });
  const [sheet, setSheet] = useState<CalculatedBuild | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [pickingSlot, setPickingSlot] = useState<string | null>(null);
  const [itemSearch, setItemSearch] = useState("");
  const [itemResults, setItemResults] = useState<ItemEntry[]>([]);

  useEffect(() => {
    if (!loadedCharacterName) return;
    api
      .getCharacterBuildInput()
      .then((inp) => {
        setBuildInput(currentDraft ? { ...inp, draft: currentDraft } : inp);
      })
      .catch(() => {});
  }, [loadedCharacterName, currentDraft]);

  useEffect(() => {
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
  }, [buildInput]);

  useEffect(() => {
    if (!pickingSlot) return;
    let cancelled = false;
    const slotFilter =
      pickingSlot === "Ring Right" || pickingSlot === "Ring Left"
        ? "Ring"
        : pickingSlot === "Main Hand" || pickingSlot === "Off Hand"
          ? ""
          : pickingSlot;
    api
      .queryItems({ query: itemSearch, slot: slotFilter, limit: 40, offset: 0 })
      .then((res) => !cancelled && setItemResults(res.items))
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [pickingSlot, itemSearch]);

  const setSlotItem = (slot: string, itemId: string | null) => {
    setBuildInput((prev) => {
      const next = { ...prev.equipped_items };
      if (!itemId) delete next[slot];
      else next[slot] = itemId;
      return { ...prev, equipped_items: next };
    });
    setPickingSlot(null);
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="banner">
        <div className="btn-row" style={{ alignItems: "center" }}>
          <strong>Build Calculator</strong>
          {loadedCharacterName && (
            <span className="badge gold">Synced with {loadedCharacterName}</span>
          )}
          <label style={{ fontSize: 13 }}>
            Level:{" "}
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
              style={{ width: 68 }}
            />
          </label>
          {(["normal", "elite", "ultimate"] as Difficulty[]).map((d) => (
            <button
              key={d}
              className={buildInput.difficulty === d ? "primary" : ""}
              onClick={() => setBuildInput((p) => ({ ...p, difficulty: d }))}
            >
              {d[0].toUpperCase() + d.slice(1)}
            </button>
          ))}
        </div>
      </div>

      {error && <div className="banner error">{error}</div>}

      <div className="tree-layout">
        <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          <div className="panel-card">
            <h3 style={{ marginTop: 0 }}>Equipped Gear ({Object.keys(buildInput.equipped_items).length}/14)</h3>
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fill, minmax(230px, 1fr))",
                gap: 8,
              }}
            >
              {EQUIP_SLOTS.map((slot) => {
                const eqId = buildInput.equipped_items[slot];
                const label = eqId
                  ? eqId.split("/").pop()?.replace(".dbr", "") ?? eqId
                  : "Empty";
                return (
                  <div
                    key={slot}
                    style={{
                      padding: 8,
                      border: "1px solid var(--border)",
                      borderRadius: 6,
                      background: "var(--bg-2)",
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      gap: 8,
                    }}
                  >
                    <div style={{ overflow: "hidden" }}>
                      <div style={{ fontSize: 11, color: "var(--text-muted)" }}>{slot}</div>
                      <div
                        style={{
                          fontSize: 12.5,
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                        }}
                      >
                        {label}
                      </div>
                    </div>
                    <div className="btn-row">
                      <button
                        style={{ padding: "3px 8px", fontSize: 11 }}
                        onClick={() => {
                          setItemSearch("");
                          setPickingSlot(slot);
                        }}
                      >
                        Pick
                      </button>
                      {eqId && (
                        <button
                          style={{ padding: "3px 6px", fontSize: 11 }}
                          onClick={() => setSlotItem(slot, null)}
                        >
                          ×
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          {sheet && sheet.effective_skills.length > 0 && (
            <div className="panel-card">
              <h3 style={{ marginTop: 0 }}>Effective Skill Ranks</h3>
              <table className="diff-table">
                <thead>
                  <tr>
                    <th>Mastery</th>
                    <th>Skill</th>
                    <th>Invested</th>
                    <th>Gear Bonus</th>
                    <th>Effective</th>
                  </tr>
                </thead>
                <tbody>
                  {sheet.effective_skills.map((s) => (
                    <tr key={s.skill_id}>
                      <td>{s.mastery_name}</td>
                      <td>{s.skill_name}</td>
                      <td>
                        {s.invested}/{s.max_level}
                      </td>
                      <td>{s.bonus > 0 ? `+${s.bonus}` : "—"}</td>
                      <td>
                        <strong style={{ color: "var(--gold)" }}>
                          {s.effective}/{s.ultimate_level}
                        </strong>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        <div className="inspector-card">
          {sheet ? (
            <>
              <h3>
                Lv {sheet.level} {sheet.class_name}
              </h3>
              <div className="badge-row">
                <span className="badge gold">HP {sheet.health.toLocaleString()}</span>
                <span className="badge">Energy {sheet.energy.toLocaleString()}</span>
                <span className="badge">Armor {sheet.total_armor}</span>
              </div>
              <div style={{ fontSize: 13 }}>
                Physique {sheet.physique} · Cunning {sheet.cunning} · Spirit {sheet.spirit}
              </div>
              <div style={{ fontSize: 13 }}>
                OA {sheet.offensive_ability} · DA {sheet.defensive_ability} · Crit +
                {sheet.crit_damage_pct}%
              </div>
              <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                Attack {sheet.attack_speed_pct}% · Cast {sheet.cast_speed_pct}% · Run{" "}
                {sheet.run_speed_pct}%
              </div>

              <div>
                <strong style={{ fontSize: 12 }}>Resistances ({sheet.difficulty})</strong>
                <table className="diff-table" style={{ marginTop: 4 }}>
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
                          {r.overcap > 0 && (
                            <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
                              {" "}
                              (+{r.overcap}%)
                            </span>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>

              {Object.keys(sheet.damage_bonuses_pct).length > 0 && (
                <div>
                  <strong style={{ fontSize: 12 }}>Damage Bonuses</strong>
                  <div className="badge-row">
                    {Object.entries(sheet.damage_bonuses_pct).map(([k, v]) => (
                      <span key={k} className="badge gold">
                        +{v}% {k}
                      </span>
                    ))}
                  </div>
                </div>
              )}

              {sheet.unsupported_modifiers.length > 0 && (
                <div>
                  <strong style={{ fontSize: 12, color: "var(--gold)" }}>
                    Unmodeled / Conditional Modifiers
                  </strong>
                  <ul style={{ margin: "6px 0 0 16px", padding: 0, fontSize: 11.5, color: "var(--text-muted)" }}>
                    {sheet.unsupported_modifiers.map((u, idx) => (
                      <li key={idx}>{u}</li>
                    ))}
                  </ul>
                </div>
              )}
            </>
          ) : (
            <p className="inspector-desc">Calculating build sheet…</p>
          )}
        </div>
      </div>

      {pickingSlot && (
        <div className="modal-backdrop" onClick={() => setPickingSlot(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <h3>Equip Item — {pickingSlot}</h3>
            <input
              type="search"
              placeholder="Search local Item DB by name or set…"
              value={itemSearch}
              onChange={(e) => setItemSearch(e.target.value)}
              autoFocus
            />
            <div style={{ maxHeight: 380, overflow: "auto" }}>
              <table className="diff-table">
                <thead>
                  <tr>
                    <th>Item</th>
                    <th>Rarity</th>
                    <th>Lv</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {itemResults.map((item) => (
                    <tr key={item.id}>
                      <td>{item.name}</td>
                      <td>{item.rarity}</td>
                      <td>{item.level_req}</td>
                      <td style={{ textAlign: "right" }}>
                        <button
                          className="primary"
                          style={{ padding: "3px 10px", fontSize: 12 }}
                          onClick={() => setSlotItem(pickingSlot, item.id)}
                        >
                          Equip
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end" }}>
              <button onClick={() => setPickingSlot(null)}>Close</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
