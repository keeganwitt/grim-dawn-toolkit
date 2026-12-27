import type { GameDatabase, RespecDraft, RespecPreview } from "../types";

interface AttributesPanelProps {
  database: GameDatabase;
  draft: RespecDraft;
  preview: RespecPreview;
  onUpdateDraft: (updater: (prev: RespecDraft) => RespecDraft) => void;
}

export function AttributesPanel({
  database,
  draft,
  preview,
  onUpdateDraft,
}: AttributesPanelProps) {
  const step = database.attribute_points_per_click;
  const rows: Array<{
    key: "physique_points" | "cunning_points" | "spirit_points";
    label: string;
    base: number;
    points: number;
    hint: string;
  }> = [
    {
      key: "physique_points",
      label: "Physique",
      base: database.base_physique,
      points: draft.physique_points,
      hint: "Health, health regeneration, defensive ability, heavy armor requirements.",
    },
    {
      key: "cunning_points",
      label: "Cunning",
      base: database.base_cunning,
      points: draft.cunning_points,
      hint: "Physical/pierce/bleed damage, offensive ability, melee & ranged weapon requirements.",
    },
    {
      key: "spirit_points",
      label: "Spirit",
      base: database.base_spirit,
      points: draft.spirit_points,
      hint: "Magical damage, energy, energy regeneration, caster armor & jewelry requirements.",
    },
  ];

  const adjust = (
    key: "physique_points" | "cunning_points" | "spirit_points",
    delta: number,
  ) => {
    onUpdateDraft((prev) => ({
      ...prev,
      [key]: Math.max(0, prev[key] + delta),
    }));
  };

  return (
    <div>
      <div className="banner">
        <div>
          <strong>Attribute Points:</strong> {preview.budgets.available_attribute_points} available
          ({preview.budgets.spent_attribute_points} / {preview.budgets.earned_attribute_points}{" "}
          earned spent)
        </div>
        <button
          className="danger"
          onClick={() =>
            onUpdateDraft((prev) => ({
              ...prev,
              physique_points: 0,
              cunning_points: 0,
              spirit_points: 0,
            }))
          }
        >
          Refund All Attributes
        </button>
      </div>

      <div className="attr-grid">
        {rows.map((row) => (
          <div key={row.key} className="panel-card">
            <h3 style={{ margin: 0 }}>{row.label}</h3>
            <div className="attr-value">{row.base + row.points * step}</div>
            <div style={{ fontSize: 12, color: "var(--text-muted)", marginBottom: 12 }}>
              {row.points} pts invested (+{row.points * step} over base {row.base})
              <div style={{ marginTop: 4 }}>{row.hint}</div>
            </div>
            <div className="btn-row">
              <button onClick={() => adjust(row.key, -10)} disabled={row.points === 0}>
                -10
              </button>
              <button onClick={() => adjust(row.key, -1)} disabled={row.points === 0}>
                -1
              </button>
              <button
                className="primary"
                onClick={() => adjust(row.key, 1)}
                disabled={preview.budgets.available_attribute_points <= 0}
              >
                +1
              </button>
              <button
                onClick={() =>
                  adjust(row.key, Math.min(10, Math.max(0, preview.budgets.available_attribute_points)))
                }
                disabled={preview.budgets.available_attribute_points <= 0}
              >
                +10
              </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
