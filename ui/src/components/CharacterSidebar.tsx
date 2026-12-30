import type {
  CharacterSummary,
  GameDatabase,
  SaveRootCandidate,
  SaveSourceKind,
} from "../types";
import { AppVersionWidget } from "./AppVersionWidget";
import { MasteryIcons } from "./MasteryIcons";

interface CharacterSidebarProps {
  database: GameDatabase | null;
  activeGameDir: string | null;
  saveRoots: SaveRootCandidate[];
  activeRootPath: string | null;
  activeRootKind: SaveSourceKind;
  characters: CharacterSummary[];
  selectedCharPath: string | null;
  loadingChars: boolean;
  gameRunning: boolean;
  onPickGameDir: () => void;
  onSelectRoot: (path: string, kind: SaveSourceKind) => void;
  onPickCustomSaveDir: () => void;
  onSelectCharacter: (summary: CharacterSummary) => void;
  onOpenNewCharacter: () => void;
  onOpenCloneCharacter: () => void;
}

export function CharacterSidebar({
  database,
  activeGameDir,
  saveRoots,
  activeRootPath,
  activeRootKind,
  characters,
  selectedCharPath,
  loadingChars,
  gameRunning,
  onPickGameDir,
  onSelectRoot,
  onPickCustomSaveDir,
  onSelectCharacter,
  onOpenNewCharacter,
  onOpenCloneCharacter,
}: CharacterSidebarProps) {
  const resolveClassName = (classId: string) => {
    if (!classId) return "Classless";
    return database?.class_names[classId] ?? classId;
  };

  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <div className="app-brand">
          <img src="/favicon.png" alt="" className="app-brand-icon" />
          <h1 className="app-title">Grim Dawn Toolkit</h1>
        </div>
        <AppVersionWidget />
      </div>

      <div className="sidebar-section">
        <h3>Game Installation</h3>
        <div style={{ fontSize: 12, wordBreak: "break-all", color: "var(--text-muted)" }}>
          {activeGameDir ?? "Not detected — select your Grim Dawn folder"}
        </div>
        {!database && (
          <div className="badge-row">
            <span className="badge err">Game Files Missing</span>
          </div>
        )}
        {database && (
          <div className="badge-row">
            {database.expansions_detected.map((exp) => (
              <span key={exp} className="badge gold">
                {exp}
              </span>
            ))}
          </div>
        )}
        <div style={{ marginTop: 8 }}>
          <button
            className={!database ? "primary" : ""}
            onClick={onPickGameDir}
            style={{ width: "100%" }}
          >
            Select Game Folder…
          </button>
        </div>
      </div>

      <div className="sidebar-section">
        <h3>Save Location</h3>
        {saveRoots.length > 0 && (
          <select
            style={{ width: "100%", marginBottom: 8 }}
            value={activeRootPath ?? ""}
            onChange={(e) => {
              const found = saveRoots.find((r) => r.path === e.target.value);
              if (found) {
                onSelectRoot(found.path, found.kind);
              }
            }}
          >
            {saveRoots.map((root) => (
              <option key={root.path} value={root.path}>
                {root.label} ({root.character_count})
              </option>
            ))}
          </select>
        )}
        <button onClick={onPickCustomSaveDir} style={{ width: "100%" }}>
          Browse Save Folder…
        </button>
        <div className="btn-row" style={{ marginTop: 8, gap: 6 }}>
          <button
            type="button"
            style={{ flex: 1, padding: "5px 8px", fontSize: 12 }}
            disabled={!activeRootPath || !database || gameRunning}
            title={
              gameRunning
                ? "Close Grim Dawn before creating characters"
                : "Create a brand-new character in this save folder"
            }
            onClick={onOpenNewCharacter}
          >
            + New
          </button>
          <button
            type="button"
            style={{ flex: 1, padding: "5px 8px", fontSize: 12 }}
            disabled={!selectedCharPath || gameRunning}
            title={
              gameRunning
                ? "Close Grim Dawn before cloning characters"
                : "Clone the currently selected character into a new character"
            }
            onClick={onOpenCloneCharacter}
          >
            Clone…
          </button>
        </div>
        {activeRootPath && (
          <div style={{ fontSize: 11, color: "var(--text-muted)", marginTop: 6, wordBreak: "break-all" }}>
            {activeRootKind === "steam_cloud" ? "Steam Cloud folder: " : "Folder: "}
            {activeRootPath}
          </div>
        )}
      </div>

      <div className="char-list">
        {loadingChars && (
          <div style={{ padding: 12, color: "var(--text-muted)", fontSize: 13 }}>
            Scanning characters…
          </div>
        )}
        {!loadingChars && characters.length === 0 && (
          <div style={{ padding: 12, color: "var(--text-muted)", fontSize: 13 }}>
            {activeRootPath ? (
              <>
                No characters found in this folder. Pick a save folder containing character
                directories or a <code>player.gdc</code> file.
              </>
            ) : (
              <>
                No Grim Dawn save folders were auto-detected. Click{" "}
                <strong>Browse Save Folder…</strong> above to select your Steam Cloud or{" "}
                <code>Documents\My Games\Grim Dawn\save\main</code> directory.
              </>
            )}
          </div>
        )}
        {characters.map((ch) => {
          const active = ch.save_path === selectedCharPath;
          const unreadable = Boolean(ch.parse_error);
          return (
            <button
              key={ch.save_path}
              className={`char-card ${active ? "active" : ""} ${unreadable ? "unreadable" : ""}`}
              title={ch.parse_error ?? undefined}
              onClick={() => onSelectCharacter(ch)}
            >
              <div className="char-card-head">
                {!unreadable && (
                  <MasteryIcons database={database} classId={ch.class_id} size={28} />
                )}
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div className="char-card-name">{ch.name}</div>
                  <div className="char-card-meta">
                    {unreadable ? (
                      <span className="badge err">Unreadable Save</span>
                    ) : (
                      <>
                        <span>
                          Lv {ch.level} · {resolveClassName(ch.class_id)}
                        </span>
                        {ch.save_format_label && (
                          <span
                            className="badge"
                            title={ch.block_versions || ch.save_format_label}
                          >
                            {ch.save_format_label}
                          </span>
                        )}
                        {ch.hardcore && <span className="badge err">HC</span>}
                      </>
                    )}
                  </div>
                </div>
              </div>
            </button>
          );
        })}
      </div>
    </aside>
  );
}
