import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import type { CollectionItemView, CollectionQueryResult } from "../types";

interface CollectionsPanelProps {
  activeRootPath: string | null;
  defaultHardcore: boolean;
  gameRunning: boolean;
  onStatusMessage: (kind: "ok" | "error", text: string) => void;
}

const ILLUSION_SLOTS = [
  "",
  "Head",
  "Shoulders",
  "Chest",
  "Hands",
  "Legs",
  "Feet",
  "Weapon 1H",
  "Weapon 2H",
  "Shield",
  "Off-Hand",
  "Medal",
];

const RARITIES = ["", "Legendary", "Epic", "Rare", "Magical", "Common"];
const PAGE_SIZE = 48;

export function CollectionsPanel({
  activeRootPath,
  defaultHardcore,
  gameRunning,
  onStatusMessage,
}: CollectionsPanelProps) {
  const [kind, setKind] = useState<"blueprints" | "illusions">("blueprints");
  const [hardcore, setHardcore] = useState<boolean>(defaultHardcore);
  const [query, setQuery] = useState("");
  const [slot, setSlot] = useState("");
  const [rarity, setRarity] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "unlocked" | "locked">("all");
  const [offset, setOffset] = useState(0);

  const [result, setResult] = useState<CollectionQueryResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [mutatingId, setMutatingId] = useState<string | null>(null);
  const [unlockingAll, setUnlockingAll] = useState(false);

  const loadData = useCallback(async () => {
    if (!activeRootPath) {
      setResult(null);
      return;
    }
    setLoading(true);
    try {
      const res =
        kind === "blueprints"
          ? await api.queryBlueprints({
              saveRoot: activeRootPath,
              hardcore,
              query,
              rarity: rarity || undefined,
              statusFilter,
              limit: PAGE_SIZE,
              offset,
            })
          : await api.queryIllusionsCollection({
              saveRoot: activeRootPath,
              hardcore,
              slot: slot || undefined,
              query,
              rarity: rarity || undefined,
              statusFilter,
              limit: PAGE_SIZE,
              offset,
            });
      setResult(res);
    } catch (err) {
      onStatusMessage("error", String(err));
    } finally {
      setLoading(false);
    }
  }, [activeRootPath, kind, hardcore, slot, query, rarity, statusFilter, offset, onStatusMessage]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleToggleItem = async (item: CollectionItemView) => {
    if (!activeRootPath || gameRunning || mutatingId || unlockingAll) return;
    setMutatingId(item.id);
    try {
      const nextUnlocked = !item.unlocked;
      if (kind === "blueprints") {
        await api.setBlueprintUnlocked({
          saveRoot: activeRootPath,
          hardcore,
          blueprintId: item.id,
          unlocked: nextUnlocked,
        });
      } else {
        await api.setIllusionUnlocked({
          saveRoot: activeRootPath,
          hardcore,
          itemId: item.id,
          slot: item.slot,
          unlocked: nextUnlocked,
        });
      }
      onStatusMessage(
        "ok",
        `${nextUnlocked ? "Unlocked" : "Locked"} ${item.name} (${hardcore ? "Hardcore" : "Softcore"}).`,
      );
      await loadData();
    } catch (err) {
      onStatusMessage("error", String(err));
    } finally {
      setMutatingId(null);
    }
  };

  const handleUnlockAll = async () => {
    if (!activeRootPath || gameRunning || unlockingAll) return;
    setUnlockingAll(true);
    try {
      const added =
        kind === "blueprints"
          ? await api.unlockAllBlueprints(activeRootPath, hardcore)
          : await api.unlockAllIllusions(activeRootPath, hardcore);
      onStatusMessage(
        "ok",
        `Unlocked ${added.toLocaleString()} new ${kind} in ${hardcore ? "Hardcore" : "Softcore"} collection (backup created).`,
      );
      await loadData();
    } catch (err) {
      onStatusMessage("error", String(err));
    } finally {
      setUnlockingAll(false);
    }
  };

  if (!activeRootPath) {
    return (
      <div className="panel-card">
        <p style={{ margin: 0, color: "var(--text-muted)" }}>
          Select a save root in the sidebar to manage your Blueprints (<code>formulas.gst/.gsh</code>)
          and Illusions (<code>transmutes.gst/.gsh</code>).
        </p>
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="panel-card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            flexWrap: "wrap",
            gap: 10,
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
            <div className="mode-toggle" role="group" aria-label="Collection type">
              <button
                type="button"
                className={`mode-toggle-btn ${kind === "blueprints" ? "active" : ""}`}
                onClick={() => {
                  setKind("blueprints");
                  setOffset(0);
                }}
              >
                Blueprints
              </button>
              <button
                type="button"
                className={`mode-toggle-btn ${kind === "illusions" ? "active" : ""}`}
                onClick={() => {
                  setKind("illusions");
                  setOffset(0);
                }}
              >
                Illusions
              </button>
            </div>

            <div className="mode-toggle" role="group" aria-label="Game mode">
              <button
                type="button"
                className={`mode-toggle-btn ${!hardcore ? "active" : ""}`}
                onClick={() => {
                  setHardcore(false);
                  setOffset(0);
                }}
              >
                Softcore (.gst)
              </button>
              <button
                type="button"
                className={`mode-toggle-btn ${hardcore ? "active" : ""}`}
                onClick={() => {
                  setHardcore(true);
                  setOffset(0);
                }}
              >
                Hardcore (.gsh)
              </button>
            </div>

            {result && (
              <span className="badge gold">
                Unlocked: {result.total_unlocked.toLocaleString()} /{" "}
                {result.total_in_catalog.toLocaleString()}
              </span>
            )}
          </div>

          <button
            type="button"
            className="primary"
            disabled={gameRunning || unlockingAll || !result}
            onClick={() => void handleUnlockAll()}
          >
            {unlockingAll
              ? "Unlocking…"
              : kind === "blueprints"
                ? "Unlock All Blueprints"
                : "Unlock All Illusions"}
          </button>
        </div>

        <div className="btn-row" style={{ flexWrap: "wrap" }}>
          <input
            type="text"
            placeholder={
              kind === "blueprints"
                ? "Search blueprints (e.g. Mythical, Relic, Potion)…"
                : "Search illusions (e.g. Helm, Sword, Mantle)…"
            }
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setOffset(0);
            }}
            style={{ flex: 1, minWidth: 220 }}
          />
          {kind === "illusions" && (
            <select
              value={slot}
              onChange={(e) => {
                setSlot(e.target.value);
                setOffset(0);
              }}
            >
              {ILLUSION_SLOTS.map((s) => (
                <option key={s || "all"} value={s}>
                  {s || "All Slots"}
                </option>
              ))}
            </select>
          )}
          <select
            value={rarity}
            onChange={(e) => {
              setRarity(e.target.value);
              setOffset(0);
            }}
          >
            {RARITIES.map((r) => (
              <option key={r || "all"} value={r}>
                {r || "All Rarities"}
              </option>
            ))}
          </select>
          <select
            value={statusFilter}
            onChange={(e) => {
              setStatusFilter(e.target.value as "all" | "unlocked" | "locked");
              setOffset(0);
            }}
          >
            <option value="all">All Status</option>
            <option value="unlocked">Unlocked Only</option>
            <option value="locked">Locked Only</option>
          </select>
        </div>

        {result?.parse_warning && (
          <div className="banner warn" style={{ marginBottom: 0 }}>
            <span>{result.parse_warning}</span>
          </div>
        )}

        {result && (
          <div style={{ fontSize: 12, color: "var(--text-muted)", display: "flex", justifyContent: "space-between", flexWrap: "wrap", gap: 8 }}>
            <span>
              File: <code>{result.file_path}</code>{" "}
              {!result.file_exists && "(will be created on first unlock)"}
            </span>
            <span>
              Showing {result.items.length > 0 ? offset + 1 : 0}–
              {Math.min(offset + result.items.length, result.total_matched)} of{" "}
              {result.total_matched.toLocaleString()} matching
            </span>
          </div>
        )}
      </div>

      <div className="panel-card">
        {loading && !result ? (
          <p style={{ margin: 0, color: "var(--text-muted)" }}>Loading collection…</p>
        ) : !result || result.items.length === 0 ? (
          <p style={{ margin: 0, color: "var(--text-muted)" }}>
            No matching {kind} found for this filter.
          </p>
        ) : (
          <>
            <div className="collection-grid">
              {result.items.map((item) => {
                const busy = mutatingId === item.id;
                return (
                  <div
                    key={item.id}
                    className={`collection-row ${item.unlocked ? "unlocked" : "locked"}`}
                  >
                    <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0 }}>
                      {item.icon_data_url ? (
                        <img
                          src={item.icon_data_url}
                          alt=""
                          style={{
                            width: 32,
                            height: 32,
                            objectFit: "contain",
                            background: "#101218",
                            borderRadius: 4,
                            flexShrink: 0,
                          }}
                        />
                      ) : (
                        <div
                          style={{
                            width: 32,
                            height: 32,
                            borderRadius: 4,
                            background: "#101218",
                            flexShrink: 0,
                          }}
                        />
                      )}
                      <div style={{ minWidth: 0 }}>
                        <div
                          style={{
                            fontWeight: 600,
                            fontSize: 13,
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                          }}
                          title={item.name}
                        >
                          {item.name}
                        </div>
                        <div className="badge-row" style={{ marginTop: 3 }}>
                          <span className="badge">{item.slot}</span>
                          <span className="badge gold">{item.rarity}</span>
                          {item.level_req > 0 && <span className="badge">Lv {item.level_req}</span>}
                        </div>
                      </div>
                    </div>
                    <button
                      type="button"
                      className={item.unlocked ? "" : "primary"}
                      disabled={gameRunning || busy || unlockingAll}
                      onClick={() => void handleToggleItem(item)}
                      style={{ flexShrink: 0 }}
                    >
                      {busy ? "…" : item.unlocked ? "Unlocked ✓" : "Unlock"}
                    </button>
                  </div>
                );
              })}
            </div>

            {result.total_matched > PAGE_SIZE && (
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  marginTop: 12,
                  paddingTop: 10,
                  borderTop: "1px solid var(--border)",
                }}
              >
                <button
                  type="button"
                  disabled={offset === 0 || loading}
                  onClick={() => setOffset((prev) => Math.max(0, prev - PAGE_SIZE))}
                >
                  ← Previous
                </button>
                <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  Page {Math.floor(offset / PAGE_SIZE) + 1} of{" "}
                  {Math.ceil(result.total_matched / PAGE_SIZE)}
                </span>
                <button
                  type="button"
                  disabled={offset + PAGE_SIZE >= result.total_matched || loading}
                  onClick={() => setOffset((prev) => prev + PAGE_SIZE)}
                >
                  Next →
                </button>
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
}
