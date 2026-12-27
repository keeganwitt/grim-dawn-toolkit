import type { RespecPreview } from "../types";

interface ReviewApplyModalProps {
  characterName: string;
  preview: RespecPreview;
  applying: boolean;
  gameRunning: boolean;
  onConfirm: () => void;
  onClose: () => void;
}

export function ReviewApplyModal({
  characterName,
  preview,
  applying,
  gameRunning,
  onConfirm,
  onClose,
}: ReviewApplyModalProps) {
  const { diff, budgets } = preview;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h3>Review Respec — {characterName}</h3>

        {!preview.valid && (
          <div className="issues-list">
            {preview.issues.map((issue, i) => (
              <div key={i} className="issue-item">
                {issue.message}
              </div>
            ))}
          </div>
        )}

        {gameRunning && (
          <div className="banner error" style={{ marginBottom: 0 }}>
            <span>
              <strong>Grim Dawn is currently running.</strong> Close the game before applying
              changes to your save file.
            </span>
          </div>
        )}

        <div className="banner warn" style={{ marginBottom: 0 }}>
          <span>
            Clicking <strong>Apply Respec</strong> automatically saves a dated backup of your
            current <code>player.gdc</code> first. If the save changed outside the toolkit or the
            backup fails, nothing is written.
          </span>
        </div>

        <div className="badge-row">
          <span className="badge gold">
            Class: {diff.class_name_before} → {diff.class_name_after}
          </span>
          <span className="badge">
            Skill pts left: {budgets.available_skill_points}
          </span>
          <span className="badge">
            Attribute pts left: {budgets.available_attribute_points}
          </span>
          <span className="badge">
            Devotion pts left: {budgets.available_devotion_points}
          </span>
        </div>

        {(diff.masteries_removed.length > 0 || diff.masteries_added.length > 0) && (
          <div style={{ fontSize: 13 }}>
            {diff.masteries_removed.length > 0 && (
              <div>Masteries removed: {diff.masteries_removed.join(", ")}</div>
            )}
            {diff.masteries_added.length > 0 && (
              <div>Masteries added: {diff.masteries_added.join(", ")}</div>
            )}
          </div>
        )}

        {(diff.physique_delta !== 0 || diff.cunning_delta !== 0 || diff.spirit_delta !== 0) && (
          <div style={{ fontSize: 13 }}>
            <strong>Attributes:</strong> Physique {diff.physique_delta >= 0 ? "+" : ""}
            {diff.physique_delta}, Cunning {diff.cunning_delta >= 0 ? "+" : ""}
            {diff.cunning_delta}, Spirit {diff.spirit_delta >= 0 ? "+" : ""}
            {diff.spirit_delta}
          </div>
        )}

        {diff.skill_changes.length > 0 && (
          <div>
            <strong>Skill Changes ({diff.skill_changes.length})</strong>
            <table className="diff-table">
              <thead>
                <tr>
                  <th>Mastery</th>
                  <th>Skill</th>
                  <th>Before</th>
                  <th>After</th>
                </tr>
              </thead>
              <tbody>
                {diff.skill_changes.map((c) => (
                  <tr key={c.skill_id}>
                    <td>{c.mastery_name}</td>
                    <td>{c.skill_name}</td>
                    <td>{c.before}</td>
                    <td>{c.after}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {(diff.devotion_stars_added.length > 0 || diff.devotion_stars_removed.length > 0) && (
          <div style={{ fontSize: 13 }}>
            {diff.devotion_stars_added.length > 0 && (
              <div>Devotions added: {diff.devotion_stars_added.join(", ")}</div>
            )}
            {diff.devotion_stars_removed.length > 0 && (
              <div>Devotions removed: {diff.devotion_stars_removed.join(", ")}</div>
            )}
          </div>
        )}

        {diff.hotbar_slots_cleared > 0 && (
          <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
            {diff.hotbar_slots_cleared} hotbar slot(s) bound to removed skills will be cleared.
          </div>
        )}

        <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
          <button onClick={onClose} disabled={applying}>
            Cancel
          </button>
          <button
            className="primary"
            onClick={onConfirm}
            disabled={gameRunning || !preview.valid || !diff.has_changes || applying}
          >
            {applying ? "Applying…" : gameRunning ? "Close Grim Dawn to Apply" : "Apply Respec"}
          </button>
        </div>
      </div>
    </div>
  );
}
