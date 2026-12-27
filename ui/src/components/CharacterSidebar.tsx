import type {
  CharacterSummary,
  GameDatabase,
  SaveRootCandidate,
  SaveSourceKind,
} from "../types";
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
  onPickGameDir: () => void;
  onSelectRoot: (path: string, kind: SaveSourceKind) => void;
  onPickCustomSaveDir: () => void;
  onSelectCharacter: (summary: CharacterSummary) => void;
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
  onPickGameDir,
  onSelectRoot,
  onPickCustomSaveDir,
  onSelectCharacter,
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
      </div>

      <div className="sidebar-section">
        <h3>Game Installation</h3>
        <div style={{ fontSize: 12, wordBreak: "break-all", color: "var(--text-muted)" }}>
          {activeGameDir ?? "Not detected"}
        </div>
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
          <button onClick={onPickGameDir} style={{ width: "100%" }}>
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
            No characters found in this folder. Pick a save folder containing character directories or a{" "}
            <code>player.gdc</code> file.
          </div>
        )}
        {characters.map((ch) => {
          const active = ch.save_path === selectedCharPath;
          return (
            <button
              key={ch.save_path}
              className={`char-card ${active ? "active" : ""}`}
              onClick={() => onSelectCharacter(ch)}
            >
              <div className="char-card-head">
                <MasteryIcons database={database} classId={ch.class_id} size={28} />
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div className="char-card-name">{ch.name}</div>
                  <div className="char-card-meta">
                    <span>
                      Lv {ch.level} · {resolveClassName(ch.class_id)}
                    </span>
                    {ch.hardcore && <span className="badge err">HC</span>}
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
