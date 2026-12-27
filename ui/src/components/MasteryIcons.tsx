import { useState } from "react";
import { createPortal } from "react-dom";
import type { GameDatabase, MasteryDef } from "../types";

export function parseMasteryIndicesFromClassId(classId: string | null | undefined): number[] {
  if (!classId) return [];
  const match = classId.match(/tagSkillClassName(\d+)$/i);
  if (!match) return [];
  const digits = match[1];
  const out: number[] = [];
  for (let i = 0; i + 2 <= digits.length; i += 2) {
    const n = Number.parseInt(digits.slice(i, i + 2), 10);
    if (Number.isFinite(n) && n > 0 && !out.includes(n)) {
      out.push(n);
    }
  }
  return out;
}

interface MasteryIconsProps {
  database: GameDatabase | null;
  masteryIndices?: number[];
  classId?: string | null;
  size?: number;
}

interface HoveredPreview {
  mastery: MasteryDef;
  left: number;
  top: number;
}

export function MasteryIcons({
  database,
  masteryIndices,
  classId,
  size = 24,
}: MasteryIconsProps) {
  const [hovered, setHovered] = useState<HoveredPreview | null>(null);

  if (!database) return null;
  const indices =
    masteryIndices && masteryIndices.length > 0
      ? masteryIndices
      : parseMasteryIndicesFromClassId(classId);
  if (indices.length === 0) return null;

  const masteries = indices
    .map((idx) => database.masteries.find((m) => m.index === idx))
    .filter((m): m is MasteryDef => Boolean(m && m.icon));
  if (masteries.length === 0) return null;

  const showPreview = (mastery: MasteryDef, target: HTMLElement) => {
    const rect = target.getBoundingClientRect();
    const cardW = 296;
    const cardH = 248;
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    let left = rect.right + 10;
    if (left + cardW > vw - 12) {
      left = Math.max(12, rect.left - cardW - 10);
    }
    let top = rect.top - 12;
    if (top + cardH > vh - 12) {
      top = Math.max(12, vh - cardH - 12);
    }
    if (top < 12) top = 12;
    setHovered({ mastery, left, top });
  };

  return (
    <>
      <span className="mastery-icons-pair">
        {masteries.map((m, i) => (
          <img
            key={m.index}
            src={m.icon!}
            alt={m.name}
            className={`mastery-icon-badge ${i > 0 ? "overlap" : ""}`}
            style={{ width: size, height: size }}
            draggable={false}
            onMouseEnter={(e) => showPreview(m, e.currentTarget)}
            onMouseLeave={() => setHovered(null)}
          />
        ))}
      </span>
      {hovered &&
        createPortal(
          <div
            className="mastery-hover-popover"
            style={{ left: hovered.left, top: hovered.top }}
          >
            <img
              src={hovered.mastery.portrait ?? hovered.mastery.icon!}
              alt={hovered.mastery.name}
              className="mastery-hover-img"
              draggable={false}
            />
            <div className="mastery-hover-title">{hovered.mastery.name}</div>
          </div>,
          document.body,
        )}
    </>
  );
}
