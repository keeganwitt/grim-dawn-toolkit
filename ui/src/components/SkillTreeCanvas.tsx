import { useMemo, useState } from "react";
import type { GameDatabase, MasteryDef, RespecDraft, RespecPreview, SkillDef } from "../types";
import { MasteryIcons } from "./MasteryIcons";

interface SkillTreeCanvasProps {
  database: GameDatabase;
  draft: RespecDraft;
  preview: RespecPreview;
  onUpdateDraft: (updater: (prev: RespecDraft) => RespecDraft) => void;
}

export function SkillTreeCanvas({
  database,
  draft,
  preview,
  onUpdateDraft,
}: SkillTreeCanvasProps) {
  const [activeMasteryIndex, setActiveMasteryIndex] = useState<number>(
    draft.selected_masteries[0] ?? database.masteries[0]?.index ?? 1,
  );
  const [pinnedSkillId, setPinnedSkillId] = useState<string | null>(null);
  const [inspectedSkillId, setInspectedSkillId] = useState<string | null>(null);
  const [hoveredSkillId, setHoveredSkillId] = useState<string | null>(null);
  const [clickInvestMode, setClickInvestMode] = useState<boolean>(true);
  const [switchingTarget, setSwitchingTarget] = useState<number | "add" | null>(null);

  const selectedMasteries: MasteryDef[] = useMemo(
    () =>
      draft.selected_masteries
        .map((idx) => database.masteries.find((m) => m.index === idx))
        .filter((m): m is MasteryDef => Boolean(m)),
    [database.masteries, draft.selected_masteries],
  );

  const activeMastery =
    selectedMasteries.find((m) => m.index === activeMasteryIndex) ?? selectedMasteries[0] ?? null;

  const invalidSkillIds = useMemo(() => {
    const map = new Map<string, string[]>();
    for (const issue of preview.issues) {
      if (issue.skill_id) {
        const list = map.get(issue.skill_id) ?? [];
        list.push(issue.message);
        map.set(issue.skill_id, list);
      }
    }
    return map;
  }, [preview.issues]);

  const treeSkills = useMemo(() => {
    if (!activeMastery) return [];
    return activeMastery.skills.filter((s) => !s.is_mastery_bar);
  }, [activeMastery]);

  const coordTransform = useMemo(() => {
    if (treeSkills.length === 0) {
      return { toX: () => 100, toY: () => 100 };
    }
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    for (const s of treeSkills) {
      if (s.pos_x < minX) minX = s.pos_x;
      if (s.pos_x > maxX) maxX = s.pos_x;
      if (s.pos_y < minY) minY = s.pos_y;
      if (s.pos_y > maxY) maxY = s.pos_y;
    }
    const spanX = Math.max(1, maxX - minX);
    const spanY = Math.max(1, maxY - minY);
    const padX = 64;
    const padY = 52;
    const width = 960 - padX * 2;
    const height = 460 - padY * 2;
    return {
      toX: (x: number) => padX + ((x - minX) / spanX) * width,
      toY: (y: number) => padY + ((y - minY) / spanY) * height,
    };
  }, [treeSkills]);

  const masteryBarRank = activeMastery
    ? (draft.skill_ranks[activeMastery.mastery_bar_skill_id] ?? 0)
    : 0;

  const adjustSkill = (skill: SkillDef, delta: number) => {
    onUpdateDraft((prev) => {
      const curr = prev.skill_ranks[skill.id] ?? 0;
      const next = Math.max(0, Math.min(skill.max_level, curr + delta));
      if (next === curr) return prev;
      const nextRanks = { ...prev.skill_ranks };
      if (next === 0) {
        delete nextRanks[skill.id];
      } else {
        nextRanks[skill.id] = next;
      }
      return { ...prev, skill_ranks: nextRanks };
    });
  };

  const adjustMasteryBar = (delta: number) => {
    if (!activeMastery) return;
    onUpdateDraft((prev) => {
      const id = activeMastery.mastery_bar_skill_id;
      const curr = prev.skill_ranks[id] ?? 0;
      const next = Math.max(0, Math.min(activeMastery.max_mastery_level, curr + delta));
      const nextRanks = { ...prev.skill_ranks };
      if (next === 0) {
        delete nextRanks[id];
      } else {
        nextRanks[id] = next;
      }
      return { ...prev, skill_ranks: nextRanks };
    });
  };

  const handleReplaceOrAddMastery = (newMasteryIndex: number | null) => {
    if (switchingTarget === null) return;
    onUpdateDraft((prev) => {
      const nextRanks = { ...prev.skill_ranks };
      let nextMasteries = [...prev.selected_masteries];
      if (typeof switchingTarget === "number") {
        const oldMastery = database.masteries.find((m) => m.index === switchingTarget);
        if (oldMastery) {
          for (const sk of oldMastery.skills) {
            delete nextRanks[sk.id];
          }
        }
        nextMasteries = nextMasteries.filter((idx) => idx !== switchingTarget);
      }
      if (newMasteryIndex !== null && !nextMasteries.includes(newMasteryIndex)) {
        nextMasteries.push(newMasteryIndex);
        nextMasteries.sort((a, b) => a - b);
      }
      return { ...prev, selected_masteries: nextMasteries, skill_ranks: nextRanks };
    });
    if (newMasteryIndex !== null) {
      setActiveMasteryIndex(newMasteryIndex);
    }
    setSwitchingTarget(null);
  };

  const activeInspectorId = pinnedSkillId ?? hoveredSkillId ?? inspectedSkillId;
  const selectedSkill =
    activeInspectorId
      ? (activeMastery?.skills.find((s) => s.id === activeInspectorId) ?? null)
      : null;
  const isPinned = Boolean(pinnedSkillId && selectedSkill?.id === pinnedSkillId);
  const hoveredSkill =
    hoveredSkillId ? (treeSkills.find((s) => s.id === hoveredSkillId) ?? null) : null;

  const canAddSecondMastery =
    draft.selected_masteries.length < preview.budgets.max_masteries_allowed;

  const skillById = useMemo(() => {
    const map = new Map<string, SkillDef>();
    for (const s of treeSkills) {
      map.set(s.id, s);
    }
    return map;
  }, [treeSkills]);

  return (
    <div className="tree-layout">
      <div className="tree-card">
        <div className="tree-toolbar">
          <div className="btn-row">
            {selectedMasteries.map((m) => {
              const invested = m.skills.reduce(
                (acc, sk) => acc + (draft.skill_ranks[sk.id] ?? 0),
                0,
              );
              const isCurrent = activeMastery?.index === m.index;
              return (
                <button
                  key={m.index}
                  className={isCurrent ? "primary" : ""}
                  style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
                  onClick={() => {
                    setActiveMasteryIndex(m.index);
                    setPinnedSkillId(null);
                    setInspectedSkillId(null);
                    setHoveredSkillId(null);
                  }}
                >
                  <MasteryIcons database={database} masteryIndices={[m.index]} size={20} />
                  <span>
                    {m.name} ({invested})
                  </span>
                </button>
              );
            })}
            {canAddSecondMastery && (
              <button onClick={() => setSwitchingTarget("add")}>+ Choose Mastery</button>
            )}
          </div>

          {activeMastery && (
            <div className="btn-row" style={{ alignItems: "center" }}>
              <div className="mode-toggle" role="group" aria-label="Skill tree interaction mode">
                <button
                  type="button"
                  className={`mode-toggle-btn ${clickInvestMode ? "active" : ""}`}
                  aria-pressed={clickInvestMode}
                  onClick={() => setClickInvestMode(true)}
                  title="Edit mode: left-click adds a point, right-click removes a point"
                >
                  <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
                    <path
                      fill="currentColor"
                      d="M12.15 1.85a1.5 1.5 0 0 1 2.12 2.12l-8.5 8.5-3.02.9.9-3.02 8.5-8.5Zm1.06 1.06a.5.5 0 0 0-.71 0l-7.9 7.9-.43 1.43 1.43-.43 7.9-7.9a.5.5 0 0 0 0-.71l-.29-.29Z"
                    />
                  </svg>
                  <span>Edit</span>
                </button>
                <button
                  type="button"
                  className={`mode-toggle-btn ${!clickInvestMode ? "active" : ""}`}
                  aria-pressed={!clickInvestMode}
                  onClick={() => setClickInvestMode(false)}
                  title="View Only mode: click skills to inspect without spending or removing points"
                >
                  <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
                    <path
                      fill="currentColor"
                      d="M8 3.25C4.55 3.25 1.72 5.4.65 8c1.07 2.6 3.9 4.75 7.35 4.75s6.28-2.15 7.35-4.75C14.28 5.4 11.45 3.25 8 3.25Zm0 8c-2.66 0-4.96-1.56-5.94-3.25C3.04 6.31 5.34 4.75 8 4.75s4.96 1.56 5.94 3.25C12.96 9.69 10.66 11.25 8 11.25Zm0-5.5a2.25 2.25 0 1 0 0 4.5 2.25 2.25 0 0 0 0-4.5Zm0 3.25a1 1 0 1 1 0-2 1 1 0 0 1 0 2Z"
                    />
                  </svg>
                  <span>View Only</span>
                </button>
              </div>
              <button onClick={() => setSwitchingTarget(activeMastery.index)}>
                Switch Mastery…
              </button>
              <button
                className="danger"
                onClick={() => {
                  onUpdateDraft((prev) => {
                    const nextRanks = { ...prev.skill_ranks };
                    for (const sk of activeMastery.skills) {
                      delete nextRanks[sk.id];
                    }
                    return { ...prev, skill_ranks: nextRanks };
                  });
                }}
              >
                Refund All in {activeMastery.name}
              </button>
            </div>
          )}
        </div>

        {!activeMastery ? (
          <div className="empty-state">
            <p>No mastery selected yet.</p>
            {canAddSecondMastery && (
              <button className="primary" onClick={() => setSwitchingTarget("add")}>
                Choose a Mastery
              </button>
            )}
          </div>
        ) : (
          <>
            <div
              className="tree-stage-wrap"
              onClick={(e) => {
                if (e.target === e.currentTarget) {
                  setPinnedSkillId(null);
                  setInspectedSkillId(null);
                }
              }}
            >
              <div
                className="tree-stage"
                role="region"
                aria-label={`${activeMastery.name} skill tree`}
                onClick={(e) => {
                  if (e.target === e.currentTarget) {
                    setPinnedSkillId(null);
                    setInspectedSkillId(null);
                  }
                }}
              >
                <svg className="tree-svg" viewBox="0 0 960 460">
                  {(() => {
                    const tierColumns = new Map<number, number>();
                    for (const sk of treeSkills) {
                      if (sk.required_mastery_points > 0 && !tierColumns.has(sk.required_mastery_points)) {
                        tierColumns.set(sk.required_mastery_points, coordTransform.toX(sk.pos_x));
                      }
                    }
                    return Array.from(tierColumns.entries())
                      .sort((a, b) => a[0] - b[0])
                      .map(([reqPts, colX]) => {
                        const unlocked = masteryBarRank >= reqPts;
                        return (
                          <g key={`tier-${reqPts}`}>
                            <line
                              x1={colX}
                              y1={16}
                              x2={colX}
                              y2={440}
                              stroke={unlocked ? "rgba(214, 165, 79, 0.28)" : "rgba(90, 98, 120, 0.2)"}
                              strokeWidth={unlocked ? 2 : 1}
                              strokeDasharray={unlocked ? undefined : "4 4"}
                            />
                            <circle
                              cx={colX}
                              cy={446}
                              r={10}
                              fill={unlocked ? "#332815" : "#15171c"}
                              stroke={unlocked ? "#d6a54f" : "#42495c"}
                              strokeWidth={1.5}
                            />
                            <text
                              x={colX}
                              y={450}
                              textAnchor="middle"
                              fontSize="9.5"
                              fontWeight="600"
                              fill={unlocked ? "#e8c474" : "#7b8296"}
                            >
                              {reqPts}
                            </text>
                          </g>
                        );
                      });
                  })()}

                  {treeSkills.flatMap((sk) => {
                    const sources = sk.connector_from
                      ? [sk.connector_from]
                      : sk.dependencies;
                    return sources.map((depId) => {
                      const parent = skillById.get(depId);
                      if (!parent) return null;
                      const x1 = coordTransform.toX(parent.pos_x);
                      const y1 = coordTransform.toY(parent.pos_y);
                      const x2 = coordTransform.toX(sk.pos_x);
                      const y2 = coordTransform.toY(sk.pos_y);
                      const active =
                        (draft.skill_ranks[parent.id] ?? 0) > 0 &&
                        (draft.skill_ranks[sk.id] ?? 0) > 0;
                      const stroke = active ? "#d6a54f" : "#5e6375";
                      const strokeWidth = active ? 3 : 2;
                      if (Math.abs(y1 - y2) <= 4) {
                        return (
                          <line
                            key={`${parent.id}->${sk.id}`}
                            x1={x1}
                            y1={y1}
                            x2={x2}
                            y2={y2}
                            stroke={stroke}
                            strokeWidth={strokeWidth}
                          />
                        );
                      }
                      const bendX = x1 + (x2 - x1) * 0.42;
                      const r = 8;
                      const dirY = y2 > y1 ? 1 : -1;
                      const dirX = x2 >= x1 ? 1 : -1;
                      const d = `M ${x1} ${y1} L ${bendX - dirX * r} ${y1} Q ${bendX} ${y1} ${bendX} ${y1 + dirY * r} L ${bendX} ${y2 - dirY * r} Q ${bendX} ${y2} ${bendX + dirX * r} ${y2} L ${x2} ${y2}`;
                      return (
                        <path
                          key={`${parent.id}->${sk.id}`}
                          d={d}
                          fill="none"
                          stroke={stroke}
                          strokeWidth={strokeWidth}
                        />
                      );
                    });
                  })}
                </svg>

                {treeSkills.map((skill) => {
                  const rank = draft.skill_ranks[skill.id] ?? 0;
                  const x = coordTransform.toX(skill.pos_x);
                  const y = coordTransform.toY(skill.pos_y);
                  const locked = masteryBarRank < skill.required_mastery_points;
                  const hasError = invalidSkillIds.has(skill.id);
                  const isSelected = pinnedSkillId === skill.id;
                  const cls = [
                    "skill-node",
                    skill.is_circular ? "circular" : "",
                    rank > 0 ? "invested" : "",
                    locked && rank === 0 ? "locked" : "",
                    hasError ? "invalid" : "",
                    isSelected ? "selected" : "",
                  ]
                    .filter(Boolean)
                    .join(" ");

                  const iconSrc =
                    rank > 0 ? (skill.icon_up ?? skill.icon_down) : (skill.icon_down ?? skill.icon_up);

                  return (
                    <button
                      key={skill.id}
                      type="button"
                      className={`${cls} ${iconSrc ? "has-icon" : ""}`}
                      style={{ left: x, top: y }}
                      aria-label={`${skill.name} (${rank}/${skill.max_level})`}
                      onMouseEnter={() => {
                        setHoveredSkillId(skill.id);
                        if (!pinnedSkillId) {
                          setInspectedSkillId(skill.id);
                        }
                      }}
                      onMouseLeave={() =>
                        setHoveredSkillId((curr) => (curr === skill.id ? null : curr))
                      }
                      onClick={(e) => {
                        e.stopPropagation();
                        setInspectedSkillId(skill.id);
                        if (!clickInvestMode || e.altKey) {
                          setPinnedSkillId((curr) => (curr === skill.id ? null : skill.id));
                        } else {
                          setPinnedSkillId(null);
                          adjustSkill(skill, 1);
                        }
                      }}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        setInspectedSkillId(skill.id);
                        if (clickInvestMode) {
                          setPinnedSkillId(null);
                          adjustSkill(skill, -1);
                        }
                      }}
                      onFocus={() => {
                        if (!pinnedSkillId) {
                          setInspectedSkillId(skill.id);
                        }
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Escape") {
                          setPinnedSkillId(null);
                          setInspectedSkillId(null);
                        } else if (e.key === "+" || e.key === "=" || e.key === "ArrowUp") {
                          e.preventDefault();
                          adjustSkill(skill, 1);
                        } else if (
                          e.key === "-" ||
                          e.key === "_" ||
                          e.key === "ArrowDown" ||
                          e.key === "Backspace"
                        ) {
                          e.preventDefault();
                          adjustSkill(skill, -1);
                        }
                      }}
                    >
                      {iconSrc ? (
                        <img
                          src={iconSrc}
                          alt={skill.name}
                          className={`skill-node-icon ${rank === 0 ? "uninvested" : ""}`}
                          draggable={false}
                        />
                      ) : (
                        <span className="skill-node-name">{skill.name}</span>
                      )}
                      <span className="skill-node-rank">
                        {rank}/{skill.max_level}
                      </span>
                    </button>
                  );
                })}

                {hoveredSkill && (() => {
                  const hx = coordTransform.toX(hoveredSkill.pos_x);
                  const hy = coordTransform.toY(hoveredSkill.pos_y);
                  const placeLeft = hx > 640;
                  const placeAbove = hy > 300;
                  const hRank = draft.skill_ranks[hoveredSkill.id] ?? 0;
                  return (
                    <div
                      className="skill-tooltip"
                      style={{
                        left: placeLeft ? Math.max(12, hx - 295) : Math.min(670, hx + 46),
                        top: placeAbove ? Math.max(12, hy - 140) : Math.min(310, hy - 16),
                      }}
                    >
                      <div className="skill-tooltip-title">
                        <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
                          {(hoveredSkill.icon_up ?? hoveredSkill.icon_down) && (
                            <img
                              src={(hoveredSkill.icon_up ?? hoveredSkill.icon_down)!}
                              alt=""
                              className="skill-inline-icon"
                            />
                          )}
                          {hoveredSkill.name}
                        </span>
                        <span className="badge gold">
                          {hRank}/{hoveredSkill.max_level}
                        </span>
                      </div>
                      {hoveredSkill.required_mastery_points > 0 && (
                        <div className="skill-tooltip-meta">
                          Requires {hoveredSkill.required_mastery_points} Mastery
                        </div>
                      )}
                      {hoveredSkill.dependencies.length > 0 && (
                        <div className="skill-tooltip-meta">
                          Requires:{" "}
                          {hoveredSkill.dependencies
                            .map((dep) => skillById.get(dep)?.name ?? dep)
                            .join(hoveredSkill.dependency_all ? " and " : " or ")}
                        </div>
                      )}
                      {hoveredSkill.description && (
                        <p className="skill-tooltip-desc">{hoveredSkill.description}</p>
                      )}
                      <div className="skill-tooltip-hint">
                        {clickInvestMode
                          ? "Left-click: +1 · Right-click: -1 · Alt+Click: Pin"
                          : "View Only · Click to pin in inspector"}
                      </div>
                    </div>
                  );
                })()}
              </div>
            </div>

            <div className="mastery-bar-footer">
              <strong style={{ minWidth: 150 }}>
                {activeMastery.name} Bar: {masteryBarRank} / {activeMastery.max_mastery_level}
              </strong>
              <div className="mastery-track">
                <div
                  className="mastery-fill"
                  style={{
                    width: `${(masteryBarRank / Math.max(1, activeMastery.max_mastery_level)) * 100}%`,
                  }}
                />
              </div>
              <div className="btn-row">
                <button onClick={() => adjustMasteryBar(-5)} disabled={masteryBarRank === 0}>
                  -5
                </button>
                <button onClick={() => adjustMasteryBar(-1)} disabled={masteryBarRank === 0}>
                  -1
                </button>
                <button
                  onClick={() => adjustMasteryBar(1)}
                  disabled={masteryBarRank >= activeMastery.max_mastery_level}
                >
                  +1
                </button>
                <button
                  onClick={() => adjustMasteryBar(5)}
                  disabled={masteryBarRank >= activeMastery.max_mastery_level}
                >
                  +5
                </button>
              </div>
            </div>
          </>
        )}
      </div>

      <div className="inspector-card">
        {selectedSkill ? (
          <>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0 }}>
                {(selectedSkill.icon_up ?? selectedSkill.icon_down) && (
                  <img
                    src={(selectedSkill.icon_up ?? selectedSkill.icon_down)!}
                    alt=""
                    className="skill-inspector-icon"
                  />
                )}
                <h3 style={{ margin: 0 }}>{selectedSkill.name}</h3>
              </div>
              {isPinned && (
                <button
                  type="button"
                  className="gd-mini-btn"
                  onClick={() => setPinnedSkillId(null)}
                >
                  Unpin
                </button>
              )}
            </div>
            <div className="badge-row">
              <span className="badge gold">
                Rank {draft.skill_ranks[selectedSkill.id] ?? 0} / {selectedSkill.max_level}
              </span>
              {selectedSkill.required_mastery_points > 0 && (
                <span className="badge">
                  Requires {selectedSkill.required_mastery_points} Mastery
                </span>
              )}
              {selectedSkill.is_transmuter && <span className="badge">Transmuter</span>}
              {selectedSkill.is_modifier && <span className="badge">Modifier</span>}
            </div>
            <div className="btn-row">
              <button
                onClick={() => adjustSkill(selectedSkill, -1)}
                disabled={(draft.skill_ranks[selectedSkill.id] ?? 0) === 0}
              >
                -1 Rank
              </button>
              <button
                className="primary"
                onClick={() => adjustSkill(selectedSkill, 1)}
                disabled={(draft.skill_ranks[selectedSkill.id] ?? 0) >= selectedSkill.max_level}
              >
                +1 Rank
              </button>
              <button
                onClick={() =>
                  adjustSkill(
                    selectedSkill,
                    selectedSkill.max_level - (draft.skill_ranks[selectedSkill.id] ?? 0),
                  )
                }
              >
                Max
              </button>
              <button
                onClick={() => adjustSkill(selectedSkill, -(draft.skill_ranks[selectedSkill.id] ?? 0))}
              >
                Clear
              </button>
            </div>
            <p className="inspector-desc">
              {selectedSkill.description || "Left-click a node or press + / ArrowUp to invest; right-click or press - / ArrowDown to refund."}
            </p>
            {selectedSkill.dependencies.length > 0 && (
              <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                Requires:{" "}
                {selectedSkill.dependencies
                  .map((dep) => skillById.get(dep)?.name ?? dep)
                  .join(selectedSkill.dependency_all ? " and " : " or ")}
              </div>
            )}
          </>
        ) : (
          <p className="inspector-desc">
            Hover over any skill to inspect it, or click / Alt+Click to pin it in the inspector.
          </p>
        )}

        {preview.issues.length > 0 && (
          <div>
            <h3 style={{ color: "var(--err)", marginBottom: 6 }}>
              Validation Issues ({preview.issues.length})
            </h3>
            <div className="issues-list">
              {preview.issues.map((issue, idx) => (
                <div key={`${issue.code}-${idx}`} className="issue-item">
                  {issue.message}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>

      {switchingTarget !== null && (
        <div className="modal-backdrop" onClick={() => setSwitchingTarget(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <h3>
              {switchingTarget === "add"
                ? "Choose a Mastery"
                : `Replace ${database.masteries.find((m) => m.index === switchingTarget)?.name ?? "Mastery"}`}
            </h3>
            {typeof switchingTarget === "number" && (
              <p style={{ margin: 0, color: "var(--text-muted)" }}>
                Replacing this mastery refunds all skill points invested in it and clears removed
                skills from hotbars.
              </p>
            )}
            <div className="btn-row">
              {database.masteries
                .filter(
                  (m) =>
                    !draft.selected_masteries.includes(m.index) || m.index === switchingTarget,
                )
                .map((m) => (
                  <button
                    key={m.index}
                    className={m.index === switchingTarget ? "" : "primary"}
                    disabled={m.index === switchingTarget}
                    onClick={() => handleReplaceOrAddMastery(m.index)}
                  >
                    {m.name}
                  </button>
                ))}
              {typeof switchingTarget === "number" && (
                <button className="danger" onClick={() => handleReplaceOrAddMastery(null)}>
                  Remove Mastery Completely
                </button>
              )}
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end" }}>
              <button onClick={() => setSwitchingTarget(null)}>Cancel</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
