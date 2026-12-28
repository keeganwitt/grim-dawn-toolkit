import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { AttributesPanel } from "./components/AttributesPanel";
import { BackupHistoryPanel } from "./components/BackupHistoryPanel";
import { BuildCalculatorPanel } from "./components/BuildCalculatorPanel";
import { CharacterGearPanel } from "./components/CharacterGearPanel";
import { CharacterSidebar } from "./components/CharacterSidebar";
import { CollectionsPanel } from "./components/CollectionsPanel";
import { DatabasesPanel } from "./components/DatabasesPanel";
import { DevotionsPanel } from "./components/DevotionsPanel";
import { FactionsPanel } from "./components/FactionsPanel";
import { InventoryStashPanel } from "./components/InventoryStashPanel";
import { MasteryIcons } from "./components/MasteryIcons";
import { ReviewApplyModal } from "./components/ReviewApplyModal";
import { SkillTreeCanvas } from "./components/SkillTreeCanvas";
import { SoundtrackPlayer } from "./components/SoundtrackPlayer";
import { TransmogPanel } from "./components/TransmogPanel";
import { WorldMapShrinesPanel } from "./components/WorldMapShrinesPanel";
import type {
  BackupEntry,
  CharacterSummary,
  GameDatabase,
  LoadedCharacterPayload,
  RespecDraft,
  RespecPreview,
  SaveRootCandidate,
  SaveSourceKind,
} from "./types";

type TopSection = "respec" | "collections" | "calc" | "map_shrines" | "databases";
type RespecTab =
  | "gear"
  | "transmog"
  | "inventory"
  | "factions"
  | "skills"
  | "attributes"
  | "devotions"
  | "shrines"
  | "history";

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
  const [unreadableChar, setUnreadableChar] = useState<{
    summary: CharacterSummary;
    backups: BackupEntry[];
  } | null>(null);
  const [draft, setDraft] = useState<RespecDraft | null>(null);
  const [preview, setPreview] = useState<RespecPreview | null>(null);

  const [section, setSection] = useState<TopSection>("respec");
  const [activeTab, setActiveTab] = useState<RespecTab>("skills");
  const [mapFocusShrine, setMapFocusShrine] = useState<string | null>(null);
  const [reviewOpen, setReviewOpen] = useState(false);
  const [applying, setApplying] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [restoringId, setRestoringId] = useState<string | null>(null);
  const [gameRunning, setGameRunning] = useState(false);

  const [newCharOpen, setNewCharOpen] = useState(false);
  const [newCharName, setNewCharName] = useState("");
  const [newCharLevel, setNewCharLevel] = useState(1);
  const [newCharMale, setNewCharMale] = useState(true);
  const [newCharHardcore, setNewCharHardcore] = useState(false);
  const [creatingChar, setCreatingChar] = useState(false);

  const [cloneOpen, setCloneOpen] = useState(false);
  const [cloneName, setCloneName] = useState("");
  const [cloneHardcore, setCloneHardcore] = useState(false);
  const [cloneMale, setCloneMale] = useState(true);
  const [cloneCopyWorld, setCloneCopyWorld] = useState(true);
  const [cloningChar, setCloningChar] = useState(false);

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
    if (summary.parse_error) {
      setLoaded(null);
      setDraft(null);
      setPreview(null);
      setSection("respec");
      const backups = await api.listBackupsForPath(summary.save_path).catch(() => []);
      setUnreadableChar({ summary, backups });
      return;
    }
    setUnreadableChar(null);
    try {
      const payload = await api.loadCharacter(summary.save_path, summary.source_kind);
      setLoaded(payload);
      setDraft(payload.draft);
      setPreview(payload.preview);
      setSection("respec");
      setActiveTab("skills");
    } catch (err) {
      const backups = await api.listBackupsForPath(summary.save_path).catch(() => []);
      setLoaded(null);
      setDraft(null);
      setPreview(null);
      setUnreadableChar({
        summary: { ...summary, parse_error: String(err) },
        backups,
      });
    }
  };

  const handleRestoreUnreadableBackup = async (backupId: string) => {
    if (!unreadableChar || gameRunning) return;
    setRestoringId(backupId);
    setStatusMessage(null);
    try {
      await api.restoreBackupForPath(unreadableChar.summary.save_path, backupId);
      setStatusMessage({
        kind: "ok",
        text: `Restored backup ${backupId} for ${unreadableChar.summary.name}. Reloading character…`,
      });
      if (activeRootPath) {
        await scanRoot(activeRootPath, activeRootKind);
      }
      await handleSelectCharacter({
        ...unreadableChar.summary,
        parse_error: null,
      });
    } catch (err) {
      setStatusMessage({ kind: "error", text: String(err) });
    } finally {
      setRestoringId(null);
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

  const handleOpenCloneModal = () => {
    if (!loaded) return;
    setCloneName(`${loaded.summary.name} Copy`.slice(0, 32));
    setCloneHardcore(loaded.summary.hardcore);
    setCloneMale(true);
    setCloneCopyWorld(true);
    setCloneOpen(true);
  };

  const handleCreateNewCharacter = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeRootPath || !newCharName.trim() || gameRunning || creatingChar) return;
    setCreatingChar(true);
    setStatusMessage(null);
    try {
      const created = await api.createNewCharacter({
        saveRoot: activeRootPath,
        sourceKind: activeRootKind,
        name: newCharName.trim(),
        isMale: newCharMale,
        hardcore: newCharHardcore,
        level: Math.max(1, Math.min(100, newCharLevel || 1)),
      });
      setNewCharOpen(false);
      setNewCharName("");
      await scanRoot(activeRootPath, activeRootKind);
      await handleSelectCharacter(created);
      setSection("respec");
      setActiveTab("gear");
      setStatusMessage({
        kind: "ok",
        text: `Created new Level ${created.level} character "${created.name}".`,
      });
    } catch (err) {
      setStatusMessage({ kind: "error", text: String(err) });
    } finally {
      setCreatingChar(false);
    }
  };

  const handleCloneCharacter = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!loaded || !cloneName.trim() || gameRunning || cloningChar) return;
    setCloningChar(true);
    setStatusMessage(null);
    try {
      const cloned = await api.cloneCharacter({
        sourceSavePath: loaded.summary.save_path,
        sourceKind: loaded.summary.source_kind,
        newName: cloneName.trim(),
        hardcore: cloneHardcore,
        isMale: cloneMale,
        copyWorldProgress: cloneCopyWorld,
      });
      setCloneOpen(false);
      if (activeRootPath) {
        await scanRoot(activeRootPath, activeRootKind);
      }
      await handleSelectCharacter(cloned);
      setSection("respec");
      setStatusMessage({
        kind: "ok",
        text: `Cloned "${loaded.summary.name}" into "${cloned.name}"${
          cloned.hardcore ? " (Hardcore)" : " (Softcore)"
        }.`,
      });
    } catch (err) {
      setStatusMessage({ kind: "error", text: String(err) });
    } finally {
      setCloningChar(false);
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
        gameRunning={gameRunning}
        onPickGameDir={handlePickGameDir}
        onSelectRoot={scanRoot}
        onPickCustomSaveDir={handlePickCustomSaveDir}
        onSelectCharacter={handleSelectCharacter}
        onOpenNewCharacter={() => {
          setNewCharName("");
          setNewCharLevel(1);
          setNewCharMale(true);
          setNewCharHardcore(false);
          setNewCharOpen(true);
        }}
        onOpenCloneCharacter={handleOpenCloneModal}
      />

      <main className="main-pane">
        <header className="topbar">
          <div className="topbar-nav-groups">
            <div className="topbar-group">
              <span className="topbar-group-label">Character</span>
              <button
                className={section === "respec" ? "primary" : ""}
                onClick={() => setSection("respec")}
                title="Edit the currently selected character's gear, skills, devotions, shrines, factions, and inventory"
              >
                {loaded ? `Character · ${loaded.summary.name}` : "Character Editor"}
              </button>
            </div>

            <span className="topbar-divider" aria-hidden="true" />

            <div className="topbar-group">
              <span className="topbar-group-label">Global Tools</span>
              <div className="btn-row" style={{ gap: 6 }}>
                <button
                  className={section === "calc" ? "primary" : ""}
                  onClick={() => setSection("calc")}
                  title="Plan speculative builds independently of any saved character"
                >
                  Build Planner
                </button>
                <button
                  className={section === "map_shrines" ? "primary" : ""}
                  onClick={() => setSection("map_shrines")}
                  title="Interactive scrollable Cairn world map"
                >
                  World Map
                </button>
                <button
                  className={section === "collections" ? "primary" : ""}
                  onClick={() => setSection("collections")}
                  title="Account-wide Softcore & Hardcore Blueprints and Illusions"
                >
                  Blueprints &amp; Illusions
                </button>
                <button
                  className={section === "databases" ? "primary" : ""}
                  onClick={() => setSection("databases")}
                  title="Browse local Items, Monsters, Shattered Realm, and Pets"
                >
                  Database
                </button>
              </div>
            </div>
          </div>

          {section === "respec" && loaded && preview && (
            <div className="budget-strip">
              <span className="badge gold" style={{ gap: 6, padding: "3px 10px" }}>
                <MasteryIcons
                  database={database}
                  masteryIndices={draft?.selected_masteries}
                  classId={loaded.summary.class_id}
                  size={20}
                />
                <span>
                  Lv {loaded.summary.level} {preview.diff.class_name_after}
                </span>
              </span>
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
                className={`tab-btn ${activeTab === "factions" ? "active" : ""}`}
                onClick={() => setActiveTab("factions")}
              >
                Factions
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
                className={`tab-btn ${activeTab === "shrines" ? "active" : ""}`}
                onClick={() => setActiveTab("shrines")}
              >
                Shrines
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
          ) : !database ? (
            <div className="empty-state">
              <div className="panel-card" style={{ maxWidth: 540, width: "100%", textAlign: "left" }}>
                <h2 style={{ margin: "0 0 8px", color: "var(--gold)" }}>
                  Grim Dawn Installation Not Found
                </h2>
                <p style={{ margin: "0 0 12px", fontSize: 13, color: "var(--text-muted)" }}>
                  Grim Dawn Toolkit reads masteries, items, monsters, maps, audio, and 3D models
                  directly from your local Grim Dawn installation (<code>database/database.arz</code>
                  ). If Grim Dawn is installed in a custom Steam/GOG folder or on another drive,
                  select it below.
                </p>
                <div className="btn-row">
                  <button type="button" className="primary" onClick={() => void handlePickGameDir()}>
                    Select Grim Dawn Folder…
                  </button>
                  <button type="button" onClick={() => void handlePickCustomSaveDir()}>
                    Browse Save Folder…
                  </button>
                </div>
              </div>
            </div>
          ) : (
            section === "respec" &&
            (unreadableChar ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
                <div className="panel-card">
                  <h2 style={{ margin: "0 0 6px", color: "var(--err, #f28b82)" }}>
                    Unable to Load Character: {unreadableChar.summary.name}
                  </h2>
                  <p style={{ margin: "0 0 10px", fontSize: 13, color: "var(--text-muted)" }}>
                    This save file could not be parsed. It may be corrupted, truncated, or saved by
                    a newer Grim Dawn expansion/patch version than this build supports.
                  </p>
                  <div style={{ fontSize: 12, marginBottom: 8 }}>
                    File: <code>{unreadableChar.summary.save_path}</code>
                  </div>
                  <pre
                    style={{
                      background: "#0d1016",
                      border: "1px solid var(--border)",
                      borderRadius: 6,
                      padding: 10,
                      fontSize: 12,
                      whiteSpace: "pre-wrap",
                      wordBreak: "break-word",
                      margin: "0 0 12px",
                      color: "#f28b82",
                    }}
                  >
                    {unreadableChar.summary.parse_error}
                  </pre>
                  <button
                    type="button"
                    onClick={() => void handleSelectCharacter({ ...unreadableChar.summary, parse_error: null })}
                  >
                    Retry Loading Save
                  </button>
                </div>
                <BackupHistoryPanel
                  backups={unreadableChar.backups}
                  restoringId={restoringId}
                  gameRunning={gameRunning}
                  onRestore={handleRestoreUnreadableBackup}
                />
              </div>
            ) : !loaded || !draft || !preview ? (
              <div className="empty-state">
                <h2>Select a character to begin respeccing</h2>
                <p>
                  Choose a character from the sidebar to edit their gear, skills, devotions,
                  shrines, factions, and inventory — or use the <strong>Global Tools</strong> above
                  (<strong>Build Planner</strong>, <strong>World Map</strong>,{" "}
                  <strong>Blueprints &amp; Illusions</strong>, <strong>Database</strong>) without
                  selecting a character.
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
                    saveFormatLabel={loaded.summary.save_format_label}
                    blockVersions={loaded.summary.block_versions}
                    renaming={renaming}
                    gameRunning={gameRunning}
                    onRename={handleRename}
                    onUpdateCurrency={async (money, tributes) => {
                      const result = await api.updateCharacterCurrency(money, tributes);
                      setLoaded(result.loaded);
                      setDraft(result.loaded.draft);
                      setPreview(result.loaded.preview);
                      setStatusMessage({
                        kind: "ok",
                        text: `Updated Iron Bits to ${money.toLocaleString()} (backup created).`,
                      });
                      if (activeRootPath) {
                        void scanRoot(activeRootPath, activeRootKind);
                      }
                    }}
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
                    onOpenClone={handleOpenCloneModal}
                    onOpenInventoryTab={() => setActiveTab("inventory")}
                  />
                )}

                {activeTab === "transmog" && (
                  <TransmogPanel
                    database={database}
                    masteryIndices={draft.selected_masteries}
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

                {activeTab === "factions" && (
                  <FactionsPanel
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

                {activeTab === "shrines" && (
                  <WorldMapShrinesPanel
                    loadedCharacterName={loaded.summary.name}
                    lockedMode="shrines"
                    onLocateOnMap={(shrineName) => {
                      setMapFocusShrine(shrineName);
                      setSection("map_shrines");
                    }}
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

          {!booting && database && section === "collections" && (
            <CollectionsPanel
              activeRootPath={activeRootPath}
              defaultHardcore={loaded?.summary.hardcore ?? false}
              gameRunning={gameRunning}
              onStatusMessage={(kind, text) => setStatusMessage({ kind, text })}
            />
          )}

          {!booting && database && section === "calc" && (
            <BuildCalculatorPanel
              database={database}
              loadedCharacterName={loaded?.summary.name ?? null}
              currentDraft={draft}
              activeRootPath={activeRootPath}
              activeRootKind={activeRootKind}
              gameRunning={gameRunning}
              onCharacterCreated={(created) => {
                if (activeRootPath) {
                  void scanRoot(activeRootPath, activeRootKind);
                }
                void handleSelectCharacter(created).then(() => {
                  setSection("respec");
                  setActiveTab("gear");
                  setStatusMessage({
                    kind: "ok",
                    text: `Created character "${created.name}" from your speculative build.`,
                  });
                });
              }}
            />
          )}

          {!booting && database && section === "map_shrines" && (
            <WorldMapShrinesPanel
              loadedCharacterName={loaded?.summary.name ?? null}
              lockedMode="map"
              focusShrineName={mapFocusShrine}
              onFocusConsumed={() => setMapFocusShrine(null)}
            />
          )}

          {!booting && database && section === "databases" && <DatabasesPanel />}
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

        {newCharOpen && (
          <div className="modal-backdrop" onClick={() => setNewCharOpen(false)}>
            <div className="modal" onClick={(e) => e.stopPropagation()}>
              <h3>Create New Character</h3>
              <form
                onSubmit={(e) => void handleCreateNewCharacter(e)}
                style={{ display: "flex", flexDirection: "column", gap: 12 }}
              >
                <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 13 }}>
                  Character Name
                  <input
                    type="text"
                    maxLength={32}
                    value={newCharName}
                    onChange={(e) => setNewCharName(e.target.value)}
                    placeholder="Enter character name"
                    autoFocus
                  />
                </label>
                <div className="btn-row" style={{ alignItems: "center" }}>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 13 }}>
                    Starting Level:
                    <input
                      type="number"
                      min={1}
                      max={100}
                      value={newCharLevel}
                      onChange={(e) => setNewCharLevel(Number(e.target.value) || 1)}
                      style={{ width: 72 }}
                    />
                  </label>
                  <div className="mode-toggle" role="group" aria-label="Character gender">
                    <button
                      type="button"
                      className={`mode-toggle-btn ${newCharMale ? "active" : ""}`}
                      onClick={() => setNewCharMale(true)}
                    >
                      ♂ Male
                    </button>
                    <button
                      type="button"
                      className={`mode-toggle-btn ${!newCharMale ? "active" : ""}`}
                      onClick={() => setNewCharMale(false)}
                    >
                      ♀ Female
                    </button>
                  </div>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 13 }}>
                    <input
                      type="checkbox"
                      checked={newCharHardcore}
                      onChange={(e) => setNewCharHardcore(e.target.checked)}
                    />
                    Hardcore
                  </label>
                </div>
                <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
                  <button type="button" onClick={() => setNewCharOpen(false)} disabled={creatingChar}>
                    Cancel
                  </button>
                  <button
                    type="submit"
                    className="primary"
                    disabled={!newCharName.trim() || gameRunning || creatingChar}
                  >
                    {creatingChar ? "Creating…" : "Create Character"}
                  </button>
                </div>
              </form>
            </div>
          </div>
        )}

        {cloneOpen && loaded && (
          <div className="modal-backdrop" onClick={() => setCloneOpen(false)}>
            <div className="modal" onClick={(e) => e.stopPropagation()}>
              <h3>Clone Character — {loaded.summary.name}</h3>
              <form
                onSubmit={(e) => void handleCloneCharacter(e)}
                style={{ display: "flex", flexDirection: "column", gap: 12 }}
              >
                <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 13 }}>
                  New Character Name
                  <input
                    type="text"
                    maxLength={32}
                    value={cloneName}
                    onChange={(e) => setCloneName(e.target.value)}
                    placeholder="Enter cloned character name"
                    autoFocus
                  />
                </label>
                <div className="btn-row" style={{ alignItems: "center" }}>
                  <div className="mode-toggle" role="group" aria-label="Cloned character gender">
                    <button
                      type="button"
                      className={`mode-toggle-btn ${cloneMale ? "active" : ""}`}
                      onClick={() => setCloneMale(true)}
                    >
                      ♂ Male
                    </button>
                    <button
                      type="button"
                      className={`mode-toggle-btn ${!cloneMale ? "active" : ""}`}
                      onClick={() => setCloneMale(false)}
                    >
                      ♀ Female
                    </button>
                  </div>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 13 }}>
                    <input
                      type="checkbox"
                      checked={cloneHardcore}
                      onChange={(e) => setCloneHardcore(e.target.checked)}
                    />
                    Hardcore
                  </label>
                </div>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 13 }}>
                  <input
                    type="checkbox"
                    checked={cloneCopyWorld}
                    onChange={(e) => setCloneCopyWorld(e.target.checked)}
                  />
                  Copy quest, riftgate, and map fog-of-war progress
                </label>
                <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
                  <button type="button" onClick={() => setCloneOpen(false)} disabled={cloningChar}>
                    Cancel
                  </button>
                  <button
                    type="submit"
                    className="primary"
                    disabled={!cloneName.trim() || gameRunning || cloningChar}
                  >
                    {cloningChar ? "Cloning…" : "Clone Character"}
                  </button>
                </div>
              </form>
            </div>
          </div>
        )}

        <SoundtrackPlayer activeGameDir={activeGameDir} />
      </main>
    </div>
  );
}
