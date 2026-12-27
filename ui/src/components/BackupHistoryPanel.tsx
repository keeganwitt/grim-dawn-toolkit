import type { BackupEntry } from "../types";

interface BackupHistoryPanelProps {
  backups: BackupEntry[];
  restoringId: string | null;
  gameRunning: boolean;
  onRestore: (backupId: string) => void;
}

export function BackupHistoryPanel({
  backups,
  restoringId,
  gameRunning,
  onRestore,
}: BackupHistoryPanelProps) {
  if (backups.length === 0) {
    return (
      <div className="panel-card">
        <h3 style={{ marginTop: 0 }}>Restore History</h3>
        <p style={{ color: "var(--text-muted)", marginBottom: 0 }}>
          No backups yet for this character. An automatic dated backup is created every time you
          click Apply Respec.
        </p>
      </div>
    );
  }

  return (
    <div className="panel-card">
      <h3 style={{ marginTop: 0 }}>Restore History ({backups.length})</h3>
      <p style={{ color: "var(--text-muted)", fontSize: 13 }}>
        Restoring a snapshot automatically backs up your current save first so you can undo any
        restore.
      </p>
      <table className="diff-table">
        <thead>
          <tr>
            <th>Timestamp (UTC)</th>
            <th>Reason</th>
            <th>Size</th>
            <th>SHA-256</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {backups.map((b) => (
            <tr key={b.id}>
              <td>{b.created_at}</td>
              <td>{b.reason}</td>
              <td>{b.size_bytes.toLocaleString()} B</td>
              <td>
                <code>{b.original_sha256.slice(0, 12)}</code>
              </td>
              <td style={{ textAlign: "right" }}>
                <button
                  disabled={gameRunning || restoringId !== null}
                  title={gameRunning ? "Close Grim Dawn before restoring a backup" : undefined}
                  onClick={() => onRestore(b.id)}
                >
                  {restoringId === b.id ? "Restoring…" : "Restore"}
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
