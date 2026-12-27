import { useMemo, useState } from "react";
import type { ConstellationDef, GameDatabase, RespecDraft, RespecPreview } from "../types";

interface DevotionsPanelProps {
  database: GameDatabase;
  draft: RespecDraft;
  preview: RespecPreview;
  onUpdateDraft: (updater: (prev: RespecDraft) => RespecDraft) => void;
}

const AFFINITY_ORDER = ["Ascendant", "Chaos", "Eldritch", "Order", "Primordial"];

export function DevotionsPanel({
  database,
  draft,
  preview,
  onUpdateDraft,
}: DevotionsPanelProps) {
  const [query, setQuery] = useState("");
  const [onlyInvested, setOnlyInvested] = useState(false);

  const unlockedSet = useMemo(() => new Set(draft.devotion_stars), [draft.devotion_stars]);

  const invalidConstellations = useMemo(() => {
    const map = new Map<string, string[]>();
    for (const issue of preview.issues) {
      if (issue.constellation_id) {
        const list = map.get(issue.constellation_id) ?? [];
        list.push(issue.message);
        map.set(issue.constellation_id, list);
      }
    }
    return map;
  }, [preview.issues]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return database.constellations.filter((c) => {
      const investedCount = c.stars.filter((s) => unlockedSet.has(s.skill_id)).length;
      if (onlyInvested && investedCount === 0) return false;
      if (!q) return true;
      return (
        c.name.toLowerCase().includes(q) ||
        c.stars.some((s) => s.name.toLowerCase().includes(q)) ||
        Object.keys(c.granted_affinities).some((a) => a.toLowerCase().includes(q))
      );
    });
  }, [database.constellations, onlyInvested, query, unlockedSet]);

  const toggleStar = (skillId: string) => {
    onUpdateDraft((prev) => {
      const next = new Set(prev.devotion_stars);
      if (next.has(skillId)) {
        next.delete(skillId);
      } else {
        next.add(skillId);
      }
      return { ...prev, devotion_stars: Array.from(next).sort() };
    });
  };

  const setConstellationAll = (c: ConstellationDef, unlock: boolean) => {
    onUpdateDraft((prev) => {
      const next = new Set(prev.devotion_stars);
      for (const s of c.stars) {
        if (unlock) next.add(s.skill_id);
        else next.delete(s.skill_id);
      }
      return { ...prev, devotion_stars: Array.from(next).sort() };
    });
  };

  return (
    <div>
      <div className="banner">
        <div className="badge-row" style={{ marginTop: 0 }}>
          <strong style={{ marginRight: 6 }}>Affinities:</strong>
          {AFFINITY_ORDER.map((aff) => (
            <span key={aff} className="badge gold">
              {aff}: {preview.affinities[aff] ?? 0}
            </span>
          ))}
        </div>
        <button
          className="danger"
          onClick={() => onUpdateDraft((prev) => ({ ...prev, devotion_stars: [] }))}
        >
          Refund All Devotions
        </button>
      </div>

      <div className="btn-row" style={{ alignItems: "center" }}>
        <input
          type="search"
          placeholder="Search constellations, stars, or affinities…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          style={{ width: 320 }}
        />
        <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 13 }}>
          <input
            type="checkbox"
            checked={onlyInvested}
            onChange={(e) => setOnlyInvested(e.target.checked)}
          />
          Show invested only
        </label>
      </div>

      <div className="constellation-grid">
        {filtered.map((c) => {
          const count = c.stars.filter((s) => unlockedSet.has(s.skill_id)).length;
          const complete = count === c.stars.length;
          const errors = invalidConstellations.get(c.id) ?? [];

          return (
            <div
              key={c.id}
              className={`constellation-card ${complete ? "complete" : ""} ${errors.length > 0 ? "invalid" : ""}`}
            >
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <strong>
                  {c.name} ({count}/{c.stars.length})
                </strong>
                <div className="btn-row">
                  {count < c.stars.length && (
                    <button style={{ padding: "2px 8px", fontSize: 12 }} onClick={() => setConstellationAll(c, true)}>
                      Unlock All
                    </button>
                  )}
                  {count > 0 && (
                    <button style={{ padding: "2px 8px", fontSize: 12 }} onClick={() => setConstellationAll(c, false)}>
                      Clear
                    </button>
                  )}
                </div>
              </div>

              <div className="badge-row" style={{ marginTop: 0 }}>
                {Object.entries(c.required_affinities).map(([aff, pts]) => (
                  <span key={`req-${aff}`} className="badge">
                    Req {pts} {aff}
                  </span>
                ))}
                {Object.entries(c.granted_affinities).map(([aff, pts]) => (
                  <span key={`give-${aff}`} className="badge ok">
                    +{pts} {aff}
                  </span>
                ))}
              </div>

              {errors.map((err, i) => (
                <div key={i} className="issue-item">
                  {err}
                </div>
              ))}

              <div className="star-list">
                {c.stars.map((star) => {
                  const unlocked = unlockedSet.has(star.skill_id);
                  return (
                    <button
                      key={star.skill_id}
                      className={`star-btn ${unlocked ? "unlocked" : ""}`}
                      onClick={() => toggleStar(star.skill_id)}
                    >
                      <span>
                        {star.index}. {star.name}
                        {star.has_celestial_power ? " ★" : ""}
                      </span>
                      <span>{unlocked ? "Unlocked" : "+1 pt"}</span>
                    </button>
                  );
                })}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
