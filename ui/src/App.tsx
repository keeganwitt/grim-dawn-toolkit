import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { AttributesPanel } from "./components/AttributesPanel";
import { BackupHistoryPanel } from "./components/BackupHistoryPanel";
import { BuildCalculatorPanel } from "./components/BuildCalculatorPanel";
import { CharacterGearPanel } from "./components/CharacterGearPanel";
import { CharacterSidebar } from "./components/CharacterSidebar";
import { DatabasesPanel } from "./components/DatabasesPanel";
import { DevotionsPanel } from "./components/DevotionsPanel";
import { InventoryStashPanel } from "./components/InventoryStashPanel";
import { MasteryIcons } from "./components/MasteryIcons";
import { ReviewApplyModal } from "./components/ReviewApplyModal";
import { SkillTreeCanvas } from "./components/SkillTreeCanvas";
import { SoundtrackPlayer } from "./components/SoundtrackPlayer";
import { TransmogPanel } from "./components/TransmogPanel";
import { WorldMapShrinesPanel } from "./components/WorldMapShrinesPanel";
import type {
  CharacterSummary,
  GameDatabase,
  LoadedCharacterPayload,
  RespecDraft,
  RespecPreview,
  SaveRootCandidate,
  SaveSourceKind,
} from "./types";

type TopSection = "respec" | "calc" | "map_shrines" | "databases";
type RespecTab = "gear" | "transmog" | "inventory" | "skills" | "attributes" | "devotions" | "history";

export default function App() {
  const [database, setDatabase] = useState<GameDatabase | null>(null);
  const [activeGameDir, setActiveGameDir] = useState<string | null>(null);
  const [saveRoots, setSaveRoots] = useState<SaveRootCandidate[]>([]);
  const [activeRootPath, setActiveRootPath] = useState<string | null>(null);
  const [activeRootKind, setActiveRootKind] = useState<SaveSourceKind>("local_documents");
  const [characters, setCharacters] = useState<CharacterSummary[]>([]);
  const [loadingChars, setLoadingChars] = useState(false);
  const [booting, setBooting] = useState(true);
  const [loadingProgress, setLoadingProgress] = useState<{
    scope: string;
    percent: number;
    message: string;
  }>({
    scope: "bootstrap",
    percent: 5,
    message: "Starting Grim Dawn Toolkit…",
  });

  const [loaded, setLoaded] = useState<LoadedCharacterPayload | null>(null);
  const [draft, setDraft] = useState<RespecDraft | null>(null);
  const [preview, setPreview] = useState<RespecPreview | null>(null);

  const [section, setSection] = useState<TopSection>("respec");
  const [activeTab, setActiveTab] = useState<RespecTab>("skills");
  const [reviewOpen, setReviewOpen] = useState(false);
  const [applying, setApplying] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [restoringId, setRestoringId] = useState<string | null>(null);
  const [gameRunning, setGameRunning] = useState(false);
  const [statusMessage, setStatusMessage] = useState<{ kind: "ok" | "error"; text: string } | null>(
    null,
  );

  const recheckGameRunning = useCallback(() => {
    void api
      .checkGameRunning()
      .then((running) => setGameRunning(running))
      .catch(() => {});
  }, []);

  useEffect(() => {
    recheckGameRunning();
    const timer = window.setInterval(recheckGameRunning, 5000);
    window.addEventListener("focus", recheckGameRunning);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", recheckGameRunning);
    };
  }, [recheckGameRunning]);

  const scanRoot = useCallback(async (path: string, kind: SaveSourceKind) => {
    setActiveRootPath(path);
    setActiveRootKind(kind);
    setLoadingChars(true);
    try {
      const list = await api.listCharacters(path, kind);
      setCharacters(list);
    } catch (err) {
      setStatusMessage({ kind: "error", text: String(err) });
      setCharacters([]);
    } finally {
      setLoadingChars(false);
    }
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    void listen<{ scope: string; percent: number; message: string }>(
      "loading-progress",
      (event) => {
        setLoadingProgress(event.payload);
      },
    ).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    setBooting(true);
    api
      .bootstrap()
      .then((boot) => {
        if (cancelled) return;
        setDatabase(boot.database);
        setActiveGameDir(boot.active_game_dir);
        setSaveRoots(boot.save_roots);
        if (boot.startup_error) {
          setStatusMessage({ kind: "error", text: boot.startup_error });
        }
        if (boot.save_roots.length > 0) {
          const first = boot.save_roots[0];
          void scanRoot(first.path, first.kind);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setStatusMessage({ kind: "error", text: String(err) });
        }
      })
      .finally(() => {
        if (!cancelled) {
          setBooting(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [scanRoot]);

  const handlePickGameDir = async () => {
    const picked = await api.pickDirectory("Select Grim Dawn Installation Folder");
    if (!picked) return;
    try {
      const db = await api.setGameDir(picked);
      setDatabase(db);
      setActiveGameDir(picked);
      setStatusMessage({
        kind: "ok",
        text: `Loaded Grim Dawn database (${db.masteries.length} masteries, ${db.constellations.length} constellations).`,
      });
    } catch (err) {
      setStatusMessage({ kind: "error", text: String(err) });
    }
  };

  const handlePickCustomSaveDir = async () => {
    const picked = await api.pickDirectory("Select Grim Dawn Character Save Folder");
    if (!picked) return;
    await scanRoot(picked, "custom");
  };

  const handleSelectCharacter = async (summary: CharacterSummary) => {
    setStatusMessage(null);
    try {
      const payload = await api.loadCharacter(summary.save_path, summary.source_kind);
      setLoaded(payload);
      setDraft(payload.draft);
      setPreview(payload.preview);
      setActiveTab("skills");
    } catch (err) {
      setStatusMessage({ kind: "error", text: String(err) });
    }
  };

  const handleUpdateDraft = (updater: (prev: RespecDraft) => RespecDraft) => {
    setDraft((prev) => {
      if (!prev) return prev;
      const next = updater(prev);
      void api
        .previewRespec(next)
        .then((res) => setPreview(res))
        .catch((err) => setStatusMessage({ kind: "error", text: String(err) }));
      return next;
    });
  };

  const handleResetDraft = () => {
    if (!loaded) return;
    setDraft(loaded.draft);
    setPreview(loaded.preview);
    setStatusMessage(null);
  };

  const handleApply = async () => {
    if (!draft) return;
    setApplying(true);
    setStatusMessage(null);
    try {
      const result = await api.applyRespec(draft);
      setLoaded(result.loaded);
      setDraft(result.loaded.draft);
      setPreview(result.loaded.preview);
      setReviewOpen(false);
      setStatusMessage({
        kind: "ok",
        text: `Applied respec to ${result.loaded.summary.name}. Automatic backup saved (${result.backup.id}).`,
      });
      if (activeRootPath) {
        void scanRoot(activeRootPath, activeRootKind);
      }
    } catch (err) {
      setReviewOpen(false);
      setStatusMessage({ kind: "error", text: String(err) });
    } finally {
      setApplying(false);
    }
  };

  const handleRename = async (newName: string) => {
    setRenaming(true);
    setStatusMessage(null);
    try {
      const result = await api.renameCharacter(newName);
      setLoaded(result.loaded);
      setDraft(result.loaded.draft);
      setPreview(result.loaded.preview);
      setStatusMessage({
        kind: "ok",
        text: `Renamed character to ${result.loaded.summary.name}. Pre-rename backup saved (${result.backup.id}).`,
      });
      if (activeRootPath) {
        void scanRoot(activeRootPath, activeRootKind);
      }
    } catch (err) {
      setStatusMessage({ kind: "error", text: String(err) });
    } finally {
      setRenaming(false);
    }
  };

  const handleRestore = async (backupId: string) => {
    setRestoringId(backupId);
    setStatusMessage(null);
    try {
      const result = await api.restoreBackup(backupId);
      setLoaded(result.loaded);
      setDraft(result.loaded.draft);
      setPreview(result.loaded.preview);
      setStatusMessage({
        kind: "ok",
        text: `Restored backup ${backupId} (current version backed up as ${result.backup.id}).`,
      });
      if (activeRootPath) {
        void scanRoot(activeRootPath, activeRootKind);
      }
    } catch (err) {
      setStatusMessage({ kind: "error", text: String(err) });
    } finally {
      setRestoringId(null);
    }
  };

  return (
    <div className="app-shell">
      <CharacterSidebar
        database={database}
        activeGameDir={activeGameDir}
        saveRoots={saveRoots}
        activeRootPath={activeRootPath}
        activeRootKind={activeRootKind}
        characters={characters}
        selectedCharPath={loaded?.summary.save_path ?? null}
        loadingChars={loadingChars}
        onPickGameDir={handlePickGameDir}
        onSelectRoot={scanRoot}
        onPickCustomSaveDir={handlePickCustomSaveDir}
        onSelectCharacter={handleSelectCharacter}
      />

      <main className="main-pane">
        <header className="topbar">
          <div className="btn-row">
            <button
              className={section === "respec" ? "primary" : ""}
              onClick={() => setSection("respec")}
            >
              Character Respec
            </button>
            <button
              className={section === "calc" ? "primary" : ""}
              onClick={() => setSection("calc")}
            >
              Build Calculator
            </button>
            <button
              className={section === "map_shrines" ? "primary" : ""}
              onClick={() => setSection("map_shrines")}
            >
              Shrines &amp; World Map
            </button>
            <button
              className={section === "databases" ? "primary" : ""}
              onClick={() => setSection("databases")}
            >
              Databases (Items / Monsters / SR / Pets)
            </button>
          </div>

          {loaded && preview && (
            <div className="budget-strip">
              <span className="badge gold" style={{ gap: 6, padding: "3px 10px" }}>
                <MasteryIcons
                  database={database}
                  masteryIndices={draft?.selected_masteries}
                  classId={loaded.summary.class_id}
                  size={20}
                />
                <span>
                  {loaded.summary.name} · Lv {loaded.summary.level} {preview.diff.class_name_after}
                </span>
              </span>
              {section === "respec" && (
                <>
                  <div
                    className={`budget-pill ${preview.budgets.available_skill_points < 0 ? "over" : ""}`}
                  >
                    Skill Pts<strong>{preview.budgets.available_skill_points}</strong>
                  </div>
                  <div
                    className={`budget-pill ${preview.budgets.available_attribute_points < 0 ? "over" : ""}`}
                  >
                    Attr Pts<strong>{preview.budgets.available_attribute_points}</strong>
                  </div>
                  <div
                    className={`budget-pill ${preview.budgets.available_devotion_points < 0 ? "over" : ""}`}
                  >
                    Dev Pts<strong>{preview.budgets.available_devotion_points}</strong>
                  </div>
                  <button onClick={handleResetDraft} disabled={!preview.diff.has_changes}>
                    Reset
                  </button>
                  <button
                    className="primary"
                    onClick={() => setReviewOpen(true)}
                    disabled={!preview.diff.has_changes}
                  >
                    Review &amp; Apply…
                  </button>
                </>
              )}
            </div>
          )}
        </header>

        {section === "respec" && loaded && draft && preview && database && (
          <nav className="tabs-bar">
            <div className="tabs-group">
              <button
                className={`tab-btn ${activeTab === "gear" ? "active" : ""}`}
                onClick={() => setActiveTab("gear")}
              >
                Character &amp; Gear
              </button>
              <button
                className={`tab-btn ${activeTab === "transmog" ? "active" : ""}`}
                onClick={() => setActiveTab("transmog")}
              >
                Transmog &amp; Illusions
              </button>
              <button
                className={`tab-btn ${activeTab === "inventory" ? "active" : ""}`}
                onClick={() => setActiveTab("inventory")}
              >
                Inventory &amp; Stash
              </button>
              <button
                className={`tab-btn ${activeTab === "skills" ? "active" : ""}`}
                onClick={() => setActiveTab("skills")}
              >
                Skill Tree
              </button>
              <button
                className={`tab-btn ${activeTab === "attributes" ? "active" : ""}`}
                onClick={() => setActiveTab("attributes")}
              >
                Attributes
              </button>
              <button
                className={`tab-btn ${activeTab === "devotions" ? "active" : ""}`}
                onClick={() => setActiveTab("devotions")}
              >
                Devotions
              </button>
              <button
                className={`tab-btn ${activeTab === "history" ? "active" : ""}`}
                onClick={() => setActiveTab("history")}
              >
                Restore History ({loaded.backups.length})
              </button>
            </div>
            <button
              title="Re-read player.gdc from disk to pick up changes made in Grim Dawn or via Steam Cloud"
              onClick={() => void handleSelectCharacter(loaded.summary)}
            >
              Reload from Disk
            </button>
          </nav>
        )}

        <div className="workspace-content">
          {gameRunning && (
            <div className="banner error">
              <span>
                <strong>Grim Dawn is currently running.</strong> Editing, renaming, restoring,
                crafting, and transferring items are locked until you close the game.
              </span>
              <button type="button" onClick={recheckGameRunning}>
                Recheck
              </button>
            </div>
          )}

          {statusMessage && (
            <div className={`banner ${statusMessage.kind === "error" ? "error" : "success"}`}>
              <span>{statusMessage.text}</span>
              <button onClick={() => setStatusMessage(null)}>Dismiss</button>
            </div>
          )}

          {booting ? (
            <div className="empty-state">
              <div className="loading-card">
                <h2 style={{ margin: "0 0 6px", color: "var(--gold)" }}>
                  Loading Grim Dawn Game Data
                </h2>
                <p style={{ margin: "0 0 14px", color: "var(--text-muted)", fontSize: 13 }}>
                  {loadingProgress.message}
                </p>
                <div className="progress-track">
                  <div
                    className="progress-fill"
                    style={{ width: `${Math.max(4, Math.min(100, loadingProgress.percent))}%` }}
                  />
                </div>
                <div style={{ marginTop: 8, fontSize: 12, color: "var(--text-muted)" }}>
                  {loadingProgress.percent}% — First launch indexes your local .arz/.arc files and
                  caches them on disk so future launches open almost instantly.
                </div>
              </div>
            </div>
          ) : (
            section === "respec" &&
            (!loaded || !draft || !preview || !database ? (
              <div className="empty-state">
                <h2>Select a character to begin respeccing</h2>
                <p>
                  Choose a character from the sidebar, or switch to{" "}
                  <strong>Databases</strong>, <strong>Shrines &amp; World Map</strong>, or{" "}
                  <strong>Build Calculator</strong> above to explore your local Grim Dawn data.
                </p>
              </div>
            ) : (
              <>
                {loaded.summary.source_kind === "steam_cloud" && (
                  <div className="banner warn">
                    <span>
                      Editing a Steam Cloud save. Close Grim Dawn before applying changes so Steam
                      Cloud sync does not overwrite your edits.
                    </span>
                  </div>
                )}

                {activeTab === "gear" && (
                  <CharacterGearPanel
                    database={database}
                    masteryIndices={draft.selected_masteries}
                    characterSha={loaded.summary.sha256}
                    renaming={renaming}
                    gameRunning={gameRunning}
                    onRename={handleRename}
                    onOpenInventoryTab={() => setActiveTab("inventory")}
                  />
                )}

                {activeTab === "transmog" && (
                  <TransmogPanel
                    characterSha={loaded.summary.sha256}
                    gameRunning={gameRunning}
                    onApplied={(result, message) => {
                      setLoaded(result.loaded);
                      setDraft(result.loaded.draft);
                      setPreview(result.loaded.preview);
                      setStatusMessage({ kind: "ok", text: message });
                      if (activeRootPath) {
                        void scanRoot(activeRootPath, activeRootKind);
                      }
                    }}
                  />
                )}

                {activeTab === "inventory" && (
                  <InventoryStashPanel
                    currentCharacter={loaded.summary}
                    characters={characters}
                    activeRootPath={activeRootPath}
                    gameRunning={gameRunning}
                    onInventoryMutated={(refreshed, message) => {
                      if (refreshed) {
                        setLoaded(refreshed);
                        setDraft(refreshed.draft);
                        setPreview(refreshed.preview);
                      }
                      setStatusMessage({ kind: "ok", text: message });
                      if (activeRootPath) {
                        void scanRoot(activeRootPath, activeRootKind);
                      }
                    }}
                  />
                )}

                {activeTab === "skills" && (
                  <SkillTreeCanvas
                    database={database}
                    draft={draft}
                    preview={preview}
                    onUpdateDraft={handleUpdateDraft}
                  />
                )}

                {activeTab === "attributes" && (
                  <AttributesPanel
                    database={database}
                    draft={draft}
                    preview={preview}
                    onUpdateDraft={handleUpdateDraft}
                  />
                )}

                {activeTab === "devotions" && (
                  <DevotionsPanel
                    database={database}
                    draft={draft}
                    preview={preview}
                    onUpdateDraft={handleUpdateDraft}
                  />
                )}

                {activeTab === "history" && (
                  <BackupHistoryPanel
                    backups={loaded.backups}
                    restoringId={restoringId}
                    gameRunning={gameRunning}
                    onRestore={handleRestore}
                  />
                )}
              </>
            ))
          )}

          {!booting && section === "calc" && (
            <BuildCalculatorPanel
              database={database}
              loadedCharacterName={loaded?.summary.name ?? null}
              currentDraft={draft}
            />
          )}

          {!booting && section === "map_shrines" && (
            <WorldMapShrinesPanel loadedCharacterName={loaded?.summary.name ?? null} />
          )}

          {!booting && section === "databases" && <DatabasesPanel />}
        </div>

        {reviewOpen && loaded && preview && (
          <ReviewApplyModal
            characterName={loaded.summary.name}
            preview={preview}
            applying={applying}
            gameRunning={gameRunning}
            onConfirm={handleApply}
            onClose={() => setReviewOpen(false)}
          />
        )}

        <SoundtrackPlayer activeGameDir={activeGameDir} />
      </main>
    </div>
  );
}
