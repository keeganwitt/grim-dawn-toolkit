import { useEffect, useState } from "react";
import { api } from "../api";
import type {
  ItemEntry,
  MonsterEntry,
  PetEntry,
  ReferenceSummaryPayload,
} from "../types";

type DbTab = "items" | "monsters" | "sr_monsters" | "pets";

export function DatabasesPanel() {
  const [summary, setSummary] = useState<ReferenceSummaryPayload | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<DbTab>("items");

  const [query, setQuery] = useState("");
  const [slotFilter, setSlotFilter] = useState("");
  const [rarityFilter, setRarityFilter] = useState("");
  const [classFilter, setClassFilter] = useState("");
  const [offset, setOffset] = useState(0);

  const [items, setItems] = useState<{ total: number; rows: ItemEntry[] }>({ total: 0, rows: [] });
  const [monsters, setMonsters] = useState<{ total: number; rows: MonsterEntry[] }>({
    total: 0,
    rows: [],
  });
  const [pets, setPets] = useState<{ total: number; rows: PetEntry[] }>({ total: 0, rows: [] });

  const [selectedItem, setSelectedItem] = useState<ItemEntry | null>(null);
  const [selectedMonster, setSelectedMonster] = useState<MonsterEntry | null>(null);
  const [selectedPet, setSelectedPet] = useState<PetEntry | null>(null);

  useEffect(() => {
    setLoading(true);
    api
      .getReferenceSummary()
      .then((res) => {
        setSummary(res);
        setError(null);
      })
      .catch((err) => setError(String(err)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    if (!summary) return;
    let cancelled = false;
    const limit = 50;
    if (tab === "items") {
      api
        .queryItems({ query, slot: slotFilter, rarity: rarityFilter, limit, offset })
        .then((res) => {
          if (!cancelled) setItems({ total: res.total, rows: res.items });
        })
        .catch((err) => !cancelled && setError(String(err)));
    } else if (tab === "monsters" || tab === "sr_monsters") {
      api
        .queryMonsters({
          query,
          classification: classFilter,
          shatteredRealm: tab === "sr_monsters",
          limit,
          offset,
        })
        .then((res) => {
          if (!cancelled) setMonsters({ total: res.total, rows: res.monsters });
        })
        .catch((err) => !cancelled && setError(String(err)));
    } else if (tab === "pets") {
      api
        .queryPets({ query, limit, offset })
        .then((res) => {
          if (!cancelled) setPets({ total: res.total, rows: res.pets });
        })
        .catch((err) => !cancelled && setError(String(err)));
    }
    return () => {
      cancelled = true;
    };
  }, [summary, tab, query, slotFilter, rarityFilter, classFilter, offset]);

  const switchTab = (next: DbTab) => {
    setTab(next);
    setOffset(0);
    setQuery("");
  };

  if (loading) {
    return (
      <div className="panel-card">
        <h3 style={{ marginTop: 0 }}>Indexing Local Grim Dawn Databases…</h3>
        <p style={{ color: "var(--text-muted)" }}>
          Reading items, campaign monsters, Shattered Realm variants, and pets from your local{" "}
          <code>.arz</code> archives. Results are cached on disk for instant startup afterward.
        </p>
      </div>
    );
  }

  if (error || !summary) {
    return <div className="banner error">{error ?? "Unable to load local databases."}</div>;
  }

  const totalCount =
    tab === "items" ? items.total : tab === "pets" ? pets.total : monsters.total;

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
      <div className="btn-row">
        <button className={tab === "items" ? "primary" : ""} onClick={() => switchTab("items")}>
          Items ({summary.item_count.toLocaleString()})
        </button>
        <button className={tab === "monsters" ? "primary" : ""} onClick={() => switchTab("monsters")}>
          Monsters ({summary.monster_count.toLocaleString()})
        </button>
        <button
          className={tab === "sr_monsters" ? "primary" : ""}
          onClick={() => switchTab("sr_monsters")}
        >
          Shattered Realm Monsters ({summary.sr_monster_count.toLocaleString()})
        </button>
        <button className={tab === "pets" ? "primary" : ""} onClick={() => switchTab("pets")}>
          Pets ({summary.pet_count.toLocaleString()})
        </button>
      </div>

      {tab === "sr_monsters" && (
        <div className="panel-card">
          <strong style={{ color: "var(--gold)" }}>
            Shattered Realm Variants &amp; Shard Scaling
          </strong>
          <p style={{ margin: "6px 0 10px", fontSize: 12.5, color: "var(--text-muted)" }}>
            Shattered Realm spawns dedicated SR boss/monster variants from{" "}
            <code>records/endlessdungeon/</code> with shard-based level, health, and damage
            multipliers separate from Campaign monsters.
          </p>
          <table className="diff-table">
            <thead>
              <tr>
                <th>Shard</th>
                <th>Enemy Lv Offset</th>
                <th>HP Scale</th>
                <th>Damage Scale</th>
                <th>Notes</th>
              </tr>
            </thead>
            <tbody>
              {summary.sr_scaling.map((s) => (
                <tr key={s.shard}>
                  <td>SR {s.shard}</td>
                  <td>+{s.enemy_level_offset}</td>
                  <td>{s.health_multiplier_pct}%</td>
                  <td>{s.damage_multiplier_pct}%</td>
                  <td style={{ color: "var(--text-muted)" }}>{s.description}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <div className="btn-row" style={{ alignItems: "center" }}>
        <input
          type="search"
          placeholder={`Search ${tab.replace("_", " ")}…`}
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setOffset(0);
          }}
          style={{ width: 280 }}
        />

        {tab === "items" && (
          <>
            <select
              value={slotFilter}
              onChange={(e) => {
                setSlotFilter(e.target.value);
                setOffset(0);
              }}
            >
              <option value="">All Slots</option>
              {summary.item_slots.map((s) => (
                <option key={s} value={s}>
                  {s}
                </option>
              ))}
            </select>
            <select
              value={rarityFilter}
              onChange={(e) => {
                setRarityFilter(e.target.value);
                setOffset(0);
              }}
            >
              <option value="">All Rarities</option>
              {summary.item_rarities.map((r) => (
                <option key={r} value={r}>
                  {r}
                </option>
              ))}
            </select>
          </>
        )}

        {(tab === "monsters" || tab === "sr_monsters") && (
          <select
            value={classFilter}
            onChange={(e) => {
              setClassFilter(e.target.value);
              setOffset(0);
            }}
          >
            <option value="">All Classifications</option>
            {summary.monster_classes.map((c) => (
              <option key={c} value={c}>
                {c}
              </option>
            ))}
          </select>
        )}

        <span style={{ fontSize: 12, color: "var(--text-muted)", marginLeft: "auto" }}>
          Showing {totalCount === 0 ? 0 : offset + 1}–{Math.min(offset + 50, totalCount)} of{" "}
          {totalCount.toLocaleString()}
        </span>
        <button disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - 50))}>
          Prev
        </button>
        <button disabled={offset + 50 >= totalCount} onClick={() => setOffset(offset + 50)}>
          Next
        </button>
      </div>

      <div className="tree-layout">
        <div className="panel-card" style={{ overflow: "auto", maxHeight: 540 }}>
          {tab === "items" && (
            <table className="diff-table">
              <thead>
                <tr>
                  <th>Name</th>
                  <th>Slot</th>
                  <th>Rarity</th>
                  <th>Lv</th>
                  <th>Armor</th>
                </tr>
              </thead>
              <tbody>
                {items.rows.map((item) => (
                  <tr
                    key={item.id}
                    style={{
                      cursor: "pointer",
                      background: selectedItem?.id === item.id ? "var(--info-bg)" : undefined,
                    }}
                    onClick={() => setSelectedItem(item)}
                  >
                    <td>
                      <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                        {item.icon_data_url ? (
                          <img
                            src={item.icon_data_url}
                            alt=""
                            style={{
                              width: 26,
                              height: 26,
                              objectFit: "contain",
                              background: "#101218",
                              borderRadius: 4,
                              flexShrink: 0,
                            }}
                          />
                        ) : (
                          <div
                            style={{
                              width: 26,
                              height: 26,
                              borderRadius: 4,
                              background: "#101218",
                              flexShrink: 0,
                            }}
                          />
                        )}
                        <span>{item.name}</span>
                      </div>
                    </td>
                    <td>{item.slot}</td>
                    <td>{item.rarity}</td>
                    <td>{item.level_req}</td>
                    <td>{item.stats.armor || "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          {(tab === "monsters" || tab === "sr_monsters") && (
            <table className="diff-table">
              <thead>
                <tr>
                  <th>Name</th>
                  <th>Class</th>
                  <th>Race</th>
                  <th>Base HP</th>
                  <th>OA / DA</th>
                </tr>
              </thead>
              <tbody>
                {monsters.rows.map((m) => (
                  <tr
                    key={m.id}
                    style={{
                      cursor: "pointer",
                      background: selectedMonster?.id === m.id ? "var(--info-bg)" : undefined,
                    }}
                    onClick={() => setSelectedMonster(m)}
                  >
                    <td>{m.name}</td>
                    <td>{m.classification}</td>
                    <td>{m.race}</td>
                    <td>{m.base_health.toLocaleString()}</td>
                    <td>
                      {m.offensive_ability} / {m.defensive_ability}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          {tab === "pets" && (
            <table className="diff-table">
              <thead>
                <tr>
                  <th>Pet Name</th>
                  <th>Source Skill</th>
                  <th>Scaling</th>
                  <th>Base HP</th>
                </tr>
              </thead>
              <tbody>
                {pets.rows.map((p) => (
                  <tr
                    key={p.id}
                    style={{
                      cursor: "pointer",
                      background: selectedPet?.id === p.id ? "var(--info-bg)" : undefined,
                    }}
                    onClick={() => setSelectedPet(p)}
                  >
                    <td>{p.name}</td>
                    <td>{p.source_skill_name}</td>
                    <td>{p.scales_with_player ? "Player Bonuses" : "Pet Bonuses"}</td>
                    <td>{p.base_health.toLocaleString()}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>

        <div className="inspector-card">
          {tab === "items" && selectedItem && (
            <>
              <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                {selectedItem.icon_data_url && (
                  <img
                    src={selectedItem.icon_data_url}
                    alt={selectedItem.name}
                    style={{
                      width: 64,
                      height: 64,
                      objectFit: "contain",
                      background: "#101218",
                      border: "1px solid var(--border)",
                      borderRadius: 6,
                      padding: 4,
                      flexShrink: 0,
                    }}
                  />
                )}
                <div style={{ minWidth: 0 }}>
                  <h3 style={{ margin: 0 }}>{selectedItem.name}</h3>
                  <div className="badge-row" style={{ marginTop: 6 }}>
                    <span className="badge gold">{selectedItem.rarity}</span>
                    <span className="badge">{selectedItem.slot}</span>
                    <span className="badge">Lv {selectedItem.level_req}</span>
                    {selectedItem.set_name && (
                      <span className="badge ok">Set: {selectedItem.set_name}</span>
                    )}
                  </div>
                </div>
              </div>
              {selectedItem.stats.armor > 0 && <div>Armor: {selectedItem.stats.armor}</div>}
              {selectedItem.stats.health !== 0 && <div>Health: +{selectedItem.stats.health}</div>}
              {selectedItem.stats.offensive_ability !== 0 && (
                <div>Offensive Ability: +{selectedItem.stats.offensive_ability}</div>
              )}
              {selectedItem.stats.defensive_ability !== 0 && (
                <div>Defensive Ability: +{selectedItem.stats.defensive_ability}</div>
              )}
              {Object.entries(selectedItem.stats.resistances).map(([k, v]) => (
                <div key={k} style={{ fontSize: 12.5 }}>
                  {v > 0 ? `+${v}%` : `${v}%`} {k} Resistance
                </div>
              ))}
              {Object.entries(selectedItem.stats.damage_bonuses_pct).map(([k, v]) => (
                <div key={k} style={{ fontSize: 12.5 }}>
                  +{v}% {k} Damage
                </div>
              ))}
              {selectedItem.description && (
                <p className="inspector-desc">{selectedItem.description}</p>
              )}
              <code style={{ fontSize: 11, color: "var(--text-muted)", wordBreak: "break-all" }}>
                {selectedItem.id}
              </code>
            </>
          )}

          {(tab === "monsters" || tab === "sr_monsters") && selectedMonster && (
            <>
              <h3>{selectedMonster.name}</h3>
              <div className="badge-row">
                <span className="badge gold">{selectedMonster.classification}</span>
                <span className="badge">{selectedMonster.race}</span>
                {selectedMonster.is_shattered_realm && (
                  <span className="badge err">Shattered Realm</span>
                )}
              </div>
              <div style={{ fontSize: 13 }}>
                Base HP: {selectedMonster.base_health.toLocaleString()} · OA{" "}
                {selectedMonster.offensive_ability} / DA {selectedMonster.defensive_ability}
              </div>
              <div>
                <strong style={{ fontSize: 12 }}>Resistances</strong>
                <div className="badge-row">
                  {Object.entries(selectedMonster.resistances).map(([k, v]) => (
                    <span key={k} className="badge">
                      {k}: {v}%
                    </span>
                  ))}
                  {Object.keys(selectedMonster.resistances).length === 0 && (
                    <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                      No non-zero base resistances
                    </span>
                  )}
                </div>
              </div>
              {selectedMonster.skills.length > 0 && (
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  Skills: {selectedMonster.skills.join(", ")}
                </div>
              )}
              <code style={{ fontSize: 11, color: "var(--text-muted)", wordBreak: "break-all" }}>
                {selectedMonster.id}
              </code>
            </>
          )}

          {tab === "pets" && selectedPet && (
            <>
              <h3>{selectedPet.name}</h3>
              <div className="badge-row">
                <span className="badge gold">
                  {selectedPet.scales_with_player
                    ? "Scales with Player Bonuses"
                    : "Scales with Pet Bonuses"}
                </span>
                <span className="badge">Source: {selectedPet.source_skill_name}</span>
              </div>
              <div style={{ fontSize: 13 }}>
                Base HP: {selectedPet.base_health.toLocaleString()} · Run Speed{" "}
                {selectedPet.run_speed_pct}% · Attack Speed {selectedPet.attack_speed_pct}%
              </div>
              {Object.keys(selectedPet.resistances).length > 0 && (
                <div className="badge-row">
                  {Object.entries(selectedPet.resistances).map(([k, v]) => (
                    <span key={k} className="badge">
                      {k}: {v}%
                    </span>
                  ))}
                </div>
              )}
              {selectedPet.skills.length > 0 && (
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  Pet Abilities: {selectedPet.skills.join(", ")}
                </div>
              )}
              <code style={{ fontSize: 11, color: "var(--text-muted)", wordBreak: "break-all" }}>
                {selectedPet.id}
              </code>
            </>
          )}

          {((tab === "items" && !selectedItem) ||
            ((tab === "monsters" || tab === "sr_monsters") && !selectedMonster) ||
            (tab === "pets" && !selectedPet)) && (
            <p className="inspector-desc">Select an entry from the table to inspect its stats.</p>
          )}
        </div>
      </div>
    </div>
  );
}
