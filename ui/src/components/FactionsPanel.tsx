import { useEffect, useMemo, useState } from "react";
import { api } from "../api";
import type {
  ApplyResultPayload,
  FactionAlignment,
  FactionStandingUpdate,
  FactionStandingView,
} from "../types";

interface FactionsPanelProps {
  characterSha: string;
  gameRunning: boolean;
  onApplied: (result: ApplyResultPayload, message: string) => void;
}

const FRIENDLY_PRESETS: Array<{ label: string; value: number }> = [
  { label: "Neutral (0)", value: 0 },
  { label: "Tolerated (1)", value: 1 },
  { label: "Friendly (1,500)", value: 1500 },
  { label: "Respected (5,000)", value: 5000 },
  { label: "Honored (10,000)", value: 10000 },
  { label: "Revered (25,000)", value: 25000 },
];

const HOSTILE_PRESETS: Array<{ label: string; value: number }> = [
  { label: "Neutral (0)", value: 0 },
  { label: "Hostile (-1)", value: -1 },
  { label: "Despised (-1,500)", value: -1500 },
  { label: "Hated (-8,000)", value: -8000 },
  { label: "Nemesis (-20,000)", value: -20000 },
];

const ALL_PRESETS: Array<{ label: string; value: number }> = [
  { label: "Nemesis (-20,000)", value: -20000 },
  { label: "Hated (-8,000)", value: -8000 },
  { label: "Despised (-1,500)", value: -1500 },
  { label: "Hostile (-1)", value: -1 },
  { label: "Neutral (0)", value: 0 },
  { label: "Tolerated (1)", value: 1 },
  { label: "Friendly (1,500)", value: 1500 },
  { label: "Respected (5,000)", value: 5000 },
  { label: "Honored (10,000)", value: 10000 },
  { label: "Revered (25,000)", value: 25000 },
];

function presetsFor(alignment: FactionAlignment) {
  if (alignment === "friendly") return FRIENDLY_PRESETS;
  if (alignment === "hostile") return HOSTILE_PRESETS;
  return ALL_PRESETS;
}

function tierForValue(value: number): string {
  if (value <= -20000) return "Nemesis";
  if (value <= -8000) return "Hated";
  if (value <= -1500) return "Despised";
  if (value < 0) return "Hostile";
  if (value >= 25000) return "Revered";
  if (value >= 10000) return "Honored";
  if (value >= 5000) return "Respected";
  if (value >= 1500) return "Friendly";
  if (value > 0) return "Tolerated";
  return "Neutral";
}

function tierBadgeClass(value: number): string {
  if (value >= 10000) return "badge ok";
  if (value > 0) return "badge gold";
  if (value <= -8000) return "badge err";
  return "badge";
}

export function FactionsPanel({
  characterSha,
  gameRunning,
  onApplied,
}: FactionsPanelProps) {
  const [factions, setFactions] = useState<FactionStandingView[]>([]);
  const [draftValues, setDraftValues] = useState<Record<number, number>>({});
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    api
      .getCharacterFactions()
      .then((list) => {
        if (cancelled) return;
        setFactions(list);
        const map: Record<number, number> = {};
        for (const f of list) {
          map[f.index] = f.value;
        }
        setDraftValues(map);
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

  const pendingUpdates = useMemo<FactionStandingUpdate[]>(() => {
    const out: FactionStandingUpdate[] = [];
    for (const f of factions) {
      const next = draftValues[f.index] ?? f.value;
      if (next !== f.value) {
        out.push({ index: f.index, value: next });
      }
    }
    return out;
  }, [factions, draftValues]);

  const setFactionValue = (index: number, value: number) => {
    const clamped = Math.max(-20000, Math.min(25000, Math.round(value)));
    setDraftValues((prev) => ({ ...prev, [index]: clamped }));
  };

  const handleMaxFriendly = () => {
    setDraftValues((prev) => {
      const next = { ...prev };
      for (const f of factions) {
        if (f.alignment === "friendly") {
          next[f.index] = 25000;
        }
      }
      return next;
    });
  };

  const handleMaxHostile = () => {
    setDraftValues((prev) => {
      const next = { ...prev };
      for (const f of factions) {
        if (f.alignment === "hostile") {
          next[f.index] = -20000;
        }
      }
      return next;
    });
  };

  const handleReset = () => {
    const map: Record<number, number> = {};
    for (const f of factions) {
      map[f.index] = f.value;
    }
    setDraftValues(map);
  };

  const handleSave = async () => {
    if (pendingUpdates.length === 0 || gameRunning || saving) return;
    setSaving(true);
    setError(null);
    try {
      const result = await api.updateCharacterFactions(pendingUpdates);
      onApplied(
        result,
        `Updated reputation for ${pendingUpdates.length} faction(s) (backup created).`,
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  if (loading) {
    return (
      <div className="panel-card">
        <p style={{ margin: 0, color: "var(--text-muted)" }}>Loading character factions…</p>
      </div>
    );
  }

  const friendlyGroup = factions.filter((f) => f.alignment !== "hostile");
  const hostileGroup = factions.filter((f) => f.alignment === "hostile");

  const renderGroup = (title: string, items: FactionStandingView[]) => (
    <div className="panel-card" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      <h3 style={{ margin: "0 0 4px", color: "var(--gold)", fontSize: 15 }}>{title}</h3>
      {items.map((f) => {
        const val = draftValues[f.index] ?? f.value;
        const changed = val !== f.value;
        const presets = presetsFor(f.alignment);
        return (
          <div
            key={f.index}
            className={`faction-row ${changed ? "changed" : ""}`}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 190 }}>
              <strong style={{ fontSize: 13 }}>{f.name}</strong>
              {f.expansion !== "Base" && <span className="badge">{f.expansion}</span>}
              {f.alignment === "both" && <span className="badge gold">Choice</span>}
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
              <span className={tierBadgeClass(val)} style={{ minWidth: 78, textAlign: "center" }}>
                {tierForValue(val)}
              </span>
              <select
                value={presets.some((p) => p.value === val) ? String(val) : ""}
                disabled={gameRunning || saving}
                onChange={(e) => {
                  if (e.target.value !== "") {
                    setFactionValue(f.index, Number(e.target.value));
                  }
                }}
              >
                <option value="">Custom…</option>
                {presets.map((p) => (
                  <option key={p.value} value={String(p.value)}>
                    {p.label}
                  </option>
                ))}
              </select>
              <input
                type="number"
                min={-20000}
                max={25000}
                step={500}
                value={val}
                disabled={gameRunning || saving}
                onChange={(e) => setFactionValue(f.index, Number(e.target.value) || 0)}
                style={{ width: 92 }}
              />
            </div>
          </div>
        );
      })}
    </div>
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div
        className="panel-card"
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          flexWrap: "wrap",
          gap: 10,
        }}
      >
        <div>
          <h3 style={{ margin: 0, color: "var(--gold)" }}>Faction Reputation</h3>
          <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
            Edit standings from Nemesis (-20,000) to Revered (+25,000). A dated backup is created
            before saving.
          </span>
        </div>
        <div className="btn-row" style={{ flexWrap: "wrap" }}>
          <button
            type="button"
            disabled={gameRunning || saving}
            onClick={handleMaxFriendly}
          >
            Max Friendly (Revered)
          </button>
          <button
            type="button"
            disabled={gameRunning || saving}
            onClick={handleMaxHostile}
          >
            Max Hostile (Nemesis)
          </button>
          <button
            type="button"
            disabled={pendingUpdates.length === 0 || saving}
            onClick={handleReset}
          >
            Reset
          </button>
          <button
            type="button"
            className="primary"
            disabled={gameRunning || saving || pendingUpdates.length === 0}
            onClick={() => void handleSave()}
          >
            {saving
              ? "Saving…"
              : pendingUpdates.length > 0
                ? `Save ${pendingUpdates.length} Change${pendingUpdates.length === 1 ? "" : "s"}`
                : "No Changes"}
          </button>
        </div>
      </div>

      {error && <div className="banner error">{error}</div>}

      <div className="factions-columns">
        {renderGroup("Friendly & Story-Choice Factions", friendlyGroup)}
        {renderGroup("Hostile Factions", hostileGroup)}
      </div>
    </div>
  );
}
