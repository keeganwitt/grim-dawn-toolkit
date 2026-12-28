import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import type { Difficulty, MapPin, ShrineStatusRow, WorldMapPayload } from "../types";

interface WorldMapShrinesPanelProps {
  loadedCharacterName: string | null;
  lockedMode?: "shrines" | "map";
  focusShrineName?: string | null;
  onFocusConsumed?: () => void;
  onLocateOnMap?: (shrineName: string) => void;
}

function normalizeShrineMatchKey(name: string): string {
  return name
    .toLowerCase()
    .replace(/['’\-_,.:()]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function findBestShrinePin(shrineName: string, pins: MapPin[]): MapPin | null {
  const shrinePins = pins.filter((p) => p.kind === "shrine");
  if (shrinePins.length === 0) return null;
  const target = normalizeShrineMatchKey(shrineName);
  const targetCompact = target.replace(/\s+/g, "");
  const targetTokens = target.split(" ").filter((t) => t.length > 2);

  let best: MapPin | null = null;
  let bestScore = 0;
  for (const pin of shrinePins) {
    const norm = normalizeShrineMatchKey(pin.name);
    const compact = norm.replace(/\s+/g, "");
    if (norm === target || compact === targetCompact) {
      return pin;
    }
    let score = 0;
    if (compact.includes(targetCompact) || targetCompact.includes(compact)) {
      score += 10;
    }
    const pinTokens = norm.split(" ").filter((t) => t.length > 2);
    for (const tok of targetTokens) {
      if (pinTokens.some((pt) => pt === tok || pt.includes(tok) || tok.includes(pt))) {
        score += 3;
      }
    }
    if (score > bestScore) {
      bestScore = score;
      best = pin;
    }
  }
  return bestScore > 0 ? best : null;
}

export function WorldMapShrinesPanel({
  loadedCharacterName,
  lockedMode,
  focusShrineName,
  onFocusConsumed,
  onLocateOnMap,
}: WorldMapShrinesPanelProps) {
  const [subTab, setSubTab] = useState<"shrines" | "map">(lockedMode ?? "shrines");
  const activeMode = lockedMode ?? subTab;
  const [difficulty, setDifficulty] = useState<Difficulty>("normal");
  const [actFilter, setActFilter] = useState<number>(0);
  const [onlyMissing, setOnlyMissing] = useState(false);

  const [shrines, setShrines] = useState<ShrineStatusRow[]>([]);
  const [worldMap, setWorldMap] = useState<WorldMapPayload | null>(null);
  const [mapZoom, setMapZoom] = useState(0.65);
  const [showLabels, setShowLabels] = useState(true);
  const [showRiftgates, setShowRiftgates] = useState(true);
  const [showShrines, setShowShrines] = useState(true);
  const [mapSearch, setMapSearch] = useState("");
  const [focusedPin, setFocusedPin] = useState<MapPin | null>(null);
  const [pendingShrineName, setPendingShrineName] = useState<string | null>(null);

  const viewportRef = useRef<HTMLDivElement | null>(null);
  const dragStateRef = useRef<{
    active: boolean;
    startX: number;
    startY: number;
    scrollLeft: number;
    scrollTop: number;
  }>({ active: false, startX: 0, startY: 0, scrollLeft: 0, scrollTop: 0 });
  const centeredOnceRef = useRef(false);

  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (focusShrineName) {
      setPendingShrineName(focusShrineName);
      onFocusConsumed?.();
    }
  }, [focusShrineName, onFocusConsumed]);

  useEffect(() => {
    if (activeMode !== "shrines") {
      setLoading(false);
      return;
    }
    setLoading(true);
    api
      .getShrineChecklist()
      .then((rows) => {
        setShrines(rows);
        setError(null);
      })
      .catch((err) => setError(String(err)))
      .finally(() => setLoading(false));
  }, [loadedCharacterName, activeMode]);

  useEffect(() => {
    if (activeMode !== "map" || worldMap) return;
    api
      .getWorldMap()
      .then(setWorldMap)
      .catch((err) => setError(String(err)));
  }, [activeMode, worldMap]);

  const scrollToMapPoint = useCallback(
    (x: number, y: number, zoom = mapZoom) => {
      const vp = viewportRef.current;
      if (!vp) return;
      vp.scrollTo({
        left: Math.max(0, x * zoom - vp.clientWidth / 2),
        top: Math.max(0, y * zoom - vp.clientHeight / 2),
        behavior: "smooth",
      });
    },
    [mapZoom],
  );

  useEffect(() => {
    if (activeMode !== "map" || !worldMap) return;
    if (pendingShrineName) {
      const match = findBestShrinePin(pendingShrineName, worldMap.pins);
      setPendingShrineName(null);
      if (match) {
        const targetZoom = Math.max(mapZoom, 0.85);
        setShowShrines(true);
        setFocusedPin(match);
        setMapZoom(targetZoom);
        centeredOnceRef.current = true;
        requestAnimationFrame(() => {
          const vp = viewportRef.current;
          if (vp) {
            vp.scrollTo({
              left: Math.max(0, match.x * targetZoom - vp.clientWidth / 2),
              top: Math.max(0, match.y * targetZoom - vp.clientHeight / 2),
              behavior: "smooth",
            });
          }
        });
        return;
      }
    }
    if (centeredOnceRef.current) return;
    const vp = viewportRef.current;
    if (!vp) return;
    const devils = worldMap.pins.find((p) => p.name.toLowerCase().includes("devil's crossing"));
    const targetX = devils ? devils.x : worldMap.canvas_width / 2;
    const targetY = devils ? devils.y : worldMap.canvas_height / 2;
    vp.scrollLeft = Math.max(0, targetX * mapZoom - vp.clientWidth / 2);
    vp.scrollTop = Math.max(0, targetY * mapZoom - vp.clientHeight / 2);
    centeredOnceRef.current = true;
  }, [activeMode, worldMap, mapZoom, pendingShrineName]);

  const handleLocateShrineOnMap = (shrineName: string) => {
    if (onLocateOnMap) {
      onLocateOnMap(shrineName);
      return;
    }
    setPendingShrineName(shrineName);
    setSubTab("map");
  };

  const adjustZoomAroundCenter = useCallback(
    (nextZoom: number) => {
      const clamped = Math.max(0.25, Math.min(1.6, Number(nextZoom.toFixed(2))));
      const vp = viewportRef.current;
      if (vp) {
        const cx = (vp.scrollLeft + vp.clientWidth / 2) / mapZoom;
        const cy = (vp.scrollTop + vp.clientHeight / 2) / mapZoom;
        setMapZoom(clamped);
        requestAnimationFrame(() => {
          vp.scrollLeft = Math.max(0, cx * clamped - vp.clientWidth / 2);
          vp.scrollTop = Math.max(0, cy * clamped - vp.clientHeight / 2);
        });
      } else {
        setMapZoom(clamped);
      }
    },
    [mapZoom],
  );

  const fitWholeMap = useCallback(() => {
    if (!worldMap || !viewportRef.current) return;
    const vp = viewportRef.current;
    const fit = Math.min(
      (vp.clientWidth - 20) / worldMap.canvas_width,
      (vp.clientHeight - 20) / worldMap.canvas_height,
    );
    const clamped = Math.max(0.25, Math.min(1.0, Number(fit.toFixed(2))));
    setMapZoom(clamped);
    requestAnimationFrame(() => {
      vp.scrollLeft = 0;
      vp.scrollTop = 0;
    });
  }, [worldMap]);

  const filteredShrines = useMemo(() => {
    return shrines.filter((row) => {
      if (actFilter !== 0 && row.shrine.act !== actFilter) return false;
      const active =
        difficulty === "normal"
          ? row.shrine.normal_active
          : difficulty === "elite"
            ? row.shrine.elite_active
            : row.shrine.ultimate_active;
      if (!active) return false;
      const restored =
        difficulty === "normal"
          ? row.normal_restored
          : difficulty === "elite"
            ? row.elite_restored
            : row.ultimate_restored;
      if (onlyMissing && restored) return false;
      return true;
    });
  }, [shrines, actFilter, difficulty, onlyMissing]);

  const restoredCount = useMemo(() => {
    return shrines.filter((r) => {
      if (difficulty === "normal") return r.shrine.normal_active && r.normal_restored;
      if (difficulty === "elite") return r.shrine.elite_active && r.elite_restored;
      return r.shrine.ultimate_active && r.ultimate_restored;
    }).length;
  }, [shrines, difficulty]);

  const totalActiveCount = useMemo(() => {
    return shrines.filter((r) => {
      if (difficulty === "normal") return r.shrine.normal_active;
      if (difficulty === "elite") return r.shrine.elite_active;
      return r.shrine.ultimate_active;
    }).length;
  }, [shrines, difficulty]);

  const mapSearchMatches = useMemo(() => {
    if (!worldMap) return [];
    const q = mapSearch.trim().toLowerCase();
    if (!q) return [];
    return worldMap.pins.filter((p) => p.name.toLowerCase().includes(q)).slice(0, 10);
  }, [worldMap, mapSearch]);

  const riftgateCount = useMemo(
    () => worldMap?.pins.filter((p) => p.kind === "riftgate").length ?? 0,
    [worldMap],
  );
  const shrinePinCount = useMemo(
    () => worldMap?.pins.filter((p) => p.kind === "shrine").length ?? 0,
    [worldMap],
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
      {!lockedMode && (
        <div className="btn-row">
          <button
            className={activeMode === "shrines" ? "primary" : ""}
            onClick={() => setSubTab("shrines")}
          >
            Devotion Shrine Checklist ({restoredCount}/{totalActiveCount})
          </button>
          <button className={activeMode === "map" ? "primary" : ""} onClick={() => setSubTab("map")}>
            World Map
          </button>
        </div>
      )}

      {error && <div className="banner error">{error}</div>}

      {activeMode === "shrines" && (
        <>
          <div className="banner">
            <span>
              {loadedCharacterName ? (
                <>
                  Synced live with <strong>{loadedCharacterName}</strong>&apos;s{" "}
                  <code>player.gdc</code> shrine progress.
                </>
              ) : (
                "Select a character in the sidebar to sync discovered & restored shrines automatically."
              )}
            </span>
            <div className="btn-row">
              {(["normal", "elite", "ultimate"] as Difficulty[]).map((d) => (
                <button
                  key={d}
                  className={difficulty === d ? "primary" : ""}
                  onClick={() => setDifficulty(d)}
                >
                  {d[0].toUpperCase() + d.slice(1)}
                </button>
              ))}
            </div>
          </div>

          <div className="btn-row" style={{ alignItems: "center" }}>
            <select value={actFilter} onChange={(e) => setActFilter(Number(e.target.value))}>
              <option value={0}>All Acts</option>
              {[1, 2, 3, 4, 5, 6, 7].map((a) => (
                <option key={a} value={a}>
                  Act {a}
                </option>
              ))}
            </select>
            <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 13 }}>
              <input
                type="checkbox"
                checked={onlyMissing}
                onChange={(e) => setOnlyMissing(e.target.checked)}
              />
              Show missing only
            </label>
          </div>

          <div className="panel-card" style={{ overflow: "auto", maxHeight: 540 }}>
            {loading ? (
              <p style={{ color: "var(--text-muted)" }}>Loading shrine data…</p>
            ) : (
              <table className="diff-table">
                <thead>
                  <tr>
                    <th>Act</th>
                    <th>Shrine</th>
                    <th>Status ({difficulty})</th>
                    <th>Type</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {filteredShrines.map((row) => {
                    const restored =
                      difficulty === "normal"
                        ? row.normal_restored
                        : difficulty === "elite"
                          ? row.elite_restored
                          : row.ultimate_restored;
                    const discovered =
                      difficulty === "normal"
                        ? row.normal_discovered
                        : difficulty === "elite"
                          ? row.elite_discovered
                          : row.ultimate_discovered;
                    const locked =
                      difficulty === "normal"
                        ? row.shrine.normal_locked
                        : difficulty === "elite"
                          ? row.shrine.elite_locked
                          : row.shrine.ultimate_locked;

                    return (
                      <tr
                        key={row.shrine.id}
                        className="shrine-row-clickable"
                        title={`Locate ${row.shrine.name} on the World Map`}
                        onClick={() => handleLocateShrineOnMap(row.shrine.name)}
                      >
                        <td>Act {row.shrine.act}</td>
                        <td>{row.shrine.name}</td>
                        <td>
                          {restored ? (
                            <span className="badge ok">Restored</span>
                          ) : discovered ? (
                            <span className="badge gold">Discovered</span>
                          ) : (
                            <span className="badge">Not Restored</span>
                          )}
                        </td>
                        <td>{locked ? "Desecrated / Locked" : "Ruined"}</td>
                        <td style={{ textAlign: "right" }}>
                          <button
                            type="button"
                            className="gd-mini-btn"
                            onClick={(e) => {
                              e.stopPropagation();
                              handleLocateShrineOnMap(row.shrine.name);
                            }}
                          >
                            Show on Map
                          </button>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
          </div>
        </>
      )}

      {activeMode === "map" && (
        <div className="panel-card worldmap-card">
          {!worldMap ? (
            <p style={{ color: "var(--text-muted)", margin: 0 }}>
              Loading world map…
            </p>
          ) : (
            <>
              <div className="worldmap-toolbar">
                <div className="worldmap-search-wrap">
                  <input
                    type="text"
                    placeholder="Find riftgate or shrine…"
                    value={mapSearch}
                    onChange={(e) => setMapSearch(e.target.value)}
                    style={{ width: 220 }}
                  />
                  {mapSearchMatches.length > 0 && (
                    <div className="worldmap-search-results">
                      {mapSearchMatches.map((pin) => (
                        <button
                          key={pin.id}
                          type="button"
                          className="worldmap-search-item"
                          onClick={() => {
                            setFocusedPin(pin);
                            setMapSearch("");
                            if (pin.kind === "riftgate") setShowRiftgates(true);
                            if (pin.kind === "shrine") setShowShrines(true);
                            scrollToMapPoint(pin.x, pin.y, Math.max(mapZoom, 0.75));
                            if (mapZoom < 0.75) setMapZoom(0.75);
                          }}
                        >
                          <span>{pin.name}</span>
                          <span className={`badge ${pin.kind === "shrine" ? "gold" : "ok"}`}>
                            {pin.kind}
                          </span>
                        </button>
                      ))}
                    </div>
                  )}
                </div>

                <div className="btn-row" style={{ alignItems: "center" }}>
                  <button type="button" onClick={() => adjustZoomAroundCenter(mapZoom - 0.15)}>
                    −
                  </button>
                  <span className="badge">{Math.round(mapZoom * 100)}%</span>
                  <button type="button" onClick={() => adjustZoomAroundCenter(mapZoom + 0.15)}>
                    +
                  </button>
                  <button type="button" onClick={fitWholeMap}>
                    Fit Map
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      const dc = worldMap.pins.find((p) =>
                        p.name.toLowerCase().includes("devil's crossing"),
                      );
                      if (dc) {
                        setFocusedPin(dc);
                        scrollToMapPoint(dc.x, dc.y);
                      }
                    }}
                  >
                    Devil&apos;s Crossing
                  </button>
                </div>

                <div className="btn-row" style={{ alignItems: "center", fontSize: 12.5 }}>
                  <label className="worldmap-toggle">
                    <input
                      type="checkbox"
                      checked={showLabels}
                      onChange={(e) => setShowLabels(e.target.checked)}
                    />
                    Regions
                  </label>
                  <label className="worldmap-toggle">
                    <input
                      type="checkbox"
                      checked={showRiftgates}
                      onChange={(e) => setShowRiftgates(e.target.checked)}
                    />
                    Riftgates ({riftgateCount})
                  </label>
                  <label className="worldmap-toggle">
                    <input
                      type="checkbox"
                      checked={showShrines}
                      onChange={(e) => setShowShrines(e.target.checked)}
                    />
                    Shrines ({shrinePinCount})
                  </label>
                </div>

                {focusedPin && (
                  <span className="badge gold" style={{ marginLeft: "auto" }}>
                    {focusedPin.kind === "shrine" ? "Shrine" : "Riftgate"}: {focusedPin.name}
                  </span>
                )}
              </div>

              <div
                ref={viewportRef}
                className="worldmap-viewport"
                onMouseDown={(e) => {
                  if (e.button !== 0) return;
                  const vp = viewportRef.current;
                  if (!vp) return;
                  dragStateRef.current = {
                    active: true,
                    startX: e.clientX,
                    startY: e.clientY,
                    scrollLeft: vp.scrollLeft,
                    scrollTop: vp.scrollTop,
                  };
                  vp.classList.add("dragging");
                }}
                onMouseMove={(e) => {
                  if (!dragStateRef.current.active) return;
                  const vp = viewportRef.current;
                  if (!vp) return;
                  const dx = e.clientX - dragStateRef.current.startX;
                  const dy = e.clientY - dragStateRef.current.startY;
                  vp.scrollLeft = dragStateRef.current.scrollLeft - dx;
                  vp.scrollTop = dragStateRef.current.scrollTop - dy;
                }}
                onMouseUp={() => {
                  dragStateRef.current.active = false;
                  viewportRef.current?.classList.remove("dragging");
                }}
                onMouseLeave={() => {
                  dragStateRef.current.active = false;
                  viewportRef.current?.classList.remove("dragging");
                }}
                onWheel={(e) => {
                  if (e.ctrlKey) {
                    e.preventDefault();
                    adjustZoomAroundCenter(mapZoom + (e.deltaY < 0 ? 0.12 : -0.12));
                  }
                }}
              >
                <div
                  className="worldmap-canvas-sizer"
                  style={{
                    width: Math.round(worldMap.canvas_width * mapZoom),
                    height: Math.round(worldMap.canvas_height * mapZoom),
                  }}
                >
                  <div
                    className="worldmap-canvas"
                    style={{
                      width: worldMap.canvas_width,
                      height: worldMap.canvas_height,
                      transform: `scale(${mapZoom})`,
                    }}
                  >
                    {worldMap.tiles.map((tile) => (
                      <img
                        key={tile.name}
                        src={tile.data_url}
                        alt=""
                        draggable={false}
                        className="worldmap-tile"
                        style={{
                          left: tile.x,
                          top: tile.y,
                          width: tile.width,
                          height: tile.height,
                        }}
                      />
                    ))}

                    {showLabels &&
                      worldMap.labels.map((lbl, idx) => (
                        <div
                          key={`${lbl.name}-${idx}`}
                          className={`worldmap-label ${lbl.primary ? "primary" : "secondary"}`}
                          style={{ left: lbl.x, top: lbl.y }}
                        >
                          {lbl.name}
                        </div>
                      ))}

                    {worldMap.pins.map((pin) => {
                      if (pin.kind === "riftgate" && !showRiftgates) return null;
                      if (pin.kind === "shrine" && !showShrines) return null;
                      const isFocused = focusedPin?.id === pin.id;
                      return (
                        <button
                          key={pin.id}
                          type="button"
                          className={`worldmap-pin ${pin.kind} ${isFocused ? "focused" : ""}`}
                          style={{ left: pin.x, top: pin.y }}
                          title={`${pin.kind === "shrine" ? "Devotion Shrine" : "Riftgate"}: ${pin.name}`}
                          onClick={(e) => {
                            e.stopPropagation();
                            setFocusedPin(pin);
                          }}
                        >
                          <span className="worldmap-pin-dot" />
                          <span className="worldmap-pin-tip">{pin.name}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>

              <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                Drag or scroll to pan · Hold Ctrl + mouse wheel (or use + / −) to zoom
              </div>
            </>
          )}
        </div>
      )}
    </div>
  );
}
