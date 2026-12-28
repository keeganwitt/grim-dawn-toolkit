import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import type {
  CharacterInventoryView,
  CharacterSummary,
  ContainerRef,
  CraftItemRequest,
  CrossCharItemHit,
  CrossCharSearchResult,
  GridItemView,
  LoadedCharacterPayload,
  SharedStashCandidate,
  SharedStashView,
} from "../types";
import { CraftItemModal } from "./CraftItemModal";
import { ItemGrid } from "./ItemGrid";

interface InventoryStashPanelProps {
  currentCharacter: CharacterSummary;
  characters: CharacterSummary[];
  activeRootPath: string | null;
  gameRunning: boolean;
  onInventoryMutated: (refreshed: LoadedCharacterPayload | null, message: string) => void;
}

type PaneSource =
  | { type: "character"; savePath: string; subMode: "bag" | "stash"; tabIndex: number }
  | { type: "shared"; stashPath: string; tabIndex: number };

interface PaneData {
  charInv: CharacterInventoryView | null;
  sharedStash: SharedStashView | null;
  loading: boolean;
  error: string | null;
}

interface SelectedEntry {
  side: "left" | "right";
  container: ContainerRef;
  containerLabel: string;
  item: GridItemView;
}

export function InventoryStashPanel({
  currentCharacter,
  characters,
  activeRootPath,
  gameRunning,
  onInventoryMutated,
}: InventoryStashPanelProps) {
  const [sharedStashes, setSharedStashes] = useState<SharedStashCandidate[]>([]);
  const [leftSource, setLeftSource] = useState<PaneSource>({
    type: "character",
    savePath: currentCharacter.save_path,
    subMode: "bag",
    tabIndex: 0,
  });
  const [rightSource, setRightSource] = useState<PaneSource>(() => {
    const other = characters.find((c) => c.save_path !== currentCharacter.save_path);
    if (other) {
      return {
        type: "character",
        savePath: other.save_path,
        subMode: "stash",
        tabIndex: 0,
      };
    }
    return {
      type: "character",
      savePath: currentCharacter.save_path,
      subMode: "stash",
      tabIndex: 0,
    };
  });

  const [leftData, setLeftData] = useState<PaneData>({
    charInv: null,
    sharedStash: null,
    loading: true,
    error: null,
  });
  const [rightData, setRightData] = useState<PaneData>({
    charInv: null,
    sharedStash: null,
    loading: true,
    error: null,
  });

  const [selected, setSelected] = useState<SelectedEntry | null>(null);
  const [busy, setBusy] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [craftTarget, setCraftTarget] = useState<{
    container: ContainerRef;
    label: string;
  } | null>(null);

  const [viewMode, setViewMode] = useState<"transfer" | "search">("transfer");
  const [searchQuery, setSearchQuery] = useState("");
  const [searchSlot, setSearchSlot] = useState("");
  const [searchRarity, setSearchRarity] = useState("");
  const [searchResult, setSearchResult] = useState<CrossCharSearchResult | null>(null);
  const [searchingAll, setSearchingAll] = useState(false);

  const runGlobalSearch = useCallback(async () => {
    if (!activeRootPath) {
      setSearchResult(null);
      return;
    }
    setSearchingAll(true);
    try {
      const res = await api.searchAllInventories({
        saveRoot: activeRootPath,
        query: searchQuery,
        slot: searchSlot || undefined,
        rarity: searchRarity || undefined,
        limit: 150,
      });
      setSearchResult(res);
    } catch (err) {
      setLocalError(String(err));
    } finally {
      setSearchingAll(false);
    }
  }, [activeRootPath, searchQuery, searchSlot, searchRarity]);

  useEffect(() => {
    if (viewMode === "search") {
      void runGlobalSearch();
    }
  }, [viewMode, runGlobalSearch]);

  const handleOpenHitInPane = (hit: CrossCharItemHit) => {
    if (hit.source_kind === "shared_stash") {
      setRightSource({
        type: "shared",
        stashPath: hit.file_path,
        tabIndex: hit.container_index,
      });
    } else if (hit.source_kind === "personal_stash") {
      setLeftSource({
        type: "character",
        savePath: hit.file_path,
        subMode: "stash",
        tabIndex: hit.container_index,
      });
    } else {
      setLeftSource({
        type: "character",
        savePath: hit.file_path,
        subMode: "bag",
        tabIndex: hit.source_kind === "bag" ? hit.container_index : 0,
      });
    }
    setViewMode("transfer");
  };

  useEffect(() => {
    setLeftSource({
      type: "character",
      savePath: currentCharacter.save_path,
      subMode: "bag",
      tabIndex: 0,
    });
    setSelected(null);
  }, [currentCharacter.save_path]);

  useEffect(() => {
    if (!activeRootPath) {
      setSharedStashes([]);
      return;
    }
    api
      .listSharedStashes(activeRootPath)
      .then((list) => {
        setSharedStashes(list);
        const preferred = list.find((s) => s.hardcore === currentCharacter.hardcore) ?? list[0];
        if (preferred) {
          setRightSource((prev) =>
            prev.type === "shared"
              ? prev
              : { type: "shared", stashPath: preferred.stash_path, tabIndex: 0 },
          );
        }
      })
      .catch(() => setSharedStashes([]));
  }, [activeRootPath, currentCharacter.hardcore]);

  const loadPane = useCallback(
    async (source: PaneSource, setData: React.Dispatch<React.SetStateAction<PaneData>>) => {
      setData((prev) => ({ ...prev, loading: true, error: null }));
      try {
        if (source.type === "character") {
          const inv = await api.getCharacterInventory(source.savePath);
          setData({ charInv: inv, sharedStash: null, loading: false, error: null });
        } else {
          const st = await api.getSharedStash(source.stashPath);
          setData({ charInv: null, sharedStash: st, loading: false, error: null });
        }
      } catch (err) {
        setData({ charInv: null, sharedStash: null, loading: false, error: String(err) });
      }
    },
    [],
  );

  const reloadBoth = useCallback(() => {
    void loadPane(leftSource, setLeftData);
    void loadPane(rightSource, setRightData);
  }, [leftSource, rightSource, loadPane]);

  useEffect(() => {
    void loadPane(leftSource, setLeftData);
  }, [leftSource, loadPane, currentCharacter.sha256]);

  useEffect(() => {
    void loadPane(rightSource, setRightData);
  }, [rightSource, loadPane]);

  const activeContainerOf = (
    source: PaneSource,
    data: PaneData,
  ): {
    container: ContainerRef | null;
    label: string;
    hardcore: boolean;
    gridWidth: number;
    gridHeight: number;
    items: GridItemView[];
    tabs: Array<{ index: number; label: string; count: number }>;
  } => {
    if (source.type === "character" && data.charInv) {
      if (source.subMode === "bag") {
        const bag = data.charInv.bags[source.tabIndex] ?? data.charInv.bags[0];
        return {
          container: bag
            ? {
                kind: "character_bag",
                save_path: data.charInv.save_path,
                sack_index: bag.sack_index,
              }
            : null,
          label: `${data.charInv.name} — ${bag?.label ?? "Bag"}`,
          hardcore: data.charInv.hardcore,
          gridWidth: bag?.width ?? 12,
          gridHeight: bag?.height ?? 8,
          items: bag?.items ?? [],
          tabs: data.charInv.bags.map((b) => ({
            index: b.sack_index,
            label: b.label,
            count: b.items.length,
          })),
        };
      }
      const page =
        data.charInv.personal_stash_pages[source.tabIndex] ??
        data.charInv.personal_stash_pages[0];
      return {
        container: page
          ? {
              kind: "character_stash",
              save_path: data.charInv.save_path,
              page_index: page.page_index,
            }
          : null,
        label: `${data.charInv.name} — Personal Stash (${page?.label ?? "Tab 1"})`,
        hardcore: data.charInv.hardcore,
        gridWidth: page?.width ?? 10,
        gridHeight: page?.height ?? 18,
        items: page?.items ?? [],
        tabs: data.charInv.personal_stash_pages.map((p) => ({
          index: p.page_index,
          label: p.label,
          count: p.items.length,
        })),
      };
    }
    if (source.type === "shared" && data.sharedStash) {
      const page = data.sharedStash.pages[source.tabIndex] ?? data.sharedStash.pages[0];
      return {
        container: page
          ? {
              kind: "shared_stash",
              stash_path: data.sharedStash.stash_path,
              page_index: page.page_index,
            }
          : null,
        label: `${data.sharedStash.label} — ${page?.label ?? "Tab 1"}`,
        hardcore: data.sharedStash.hardcore,
        gridWidth: page?.width ?? 10,
        gridHeight: page?.height ?? 18,
        items: page?.items ?? [],
        tabs: data.sharedStash.pages.map((p) => ({
          index: p.page_index,
          label: p.label,
          count: p.items.length,
        })),
      };
    }
    return {
      container: null,
      label: "Loading…",
      hardcore: false,
      gridWidth: 10,
      gridHeight: 8,
      items: [],
      tabs: [],
    };
  };

  const leftView = activeContainerOf(leftSource, leftData);
  const rightView = activeContainerOf(rightSource, rightData);

  const handleTransfer = async () => {
    if (!selected || gameRunning || busy) return;
    const destView = selected.side === "left" ? rightView : leftView;
    if (!destView.container) return;
    setBusy(true);
    setLocalError(null);
    try {
      const payload = await api.transferInventoryItem(
        selected.container,
        selected.item.index,
        destView.container,
      );
      setSelected(null);
      onInventoryMutated(payload.refreshed_loaded, payload.result.message);
      reloadBoth();
    } catch (err) {
      setLocalError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRemove = async () => {
    if (!selected || gameRunning || busy) return;
    setBusy(true);
    setLocalError(null);
    try {
      const payload = await api.removeInventoryItem(selected.container, selected.item.index);
      setSelected(null);
      onInventoryMutated(payload.refreshed_loaded, payload.result.message);
      reloadBoth();
    } catch (err) {
      setLocalError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCraft = async (req: CraftItemRequest) => {
    if (!craftTarget || gameRunning || busy) return;
    setBusy(true);
    setLocalError(null);
    try {
      const payload = await api.craftInventoryItem(craftTarget.container, req);
      setCraftTarget(null);
      onInventoryMutated(payload.refreshed_loaded, payload.result.message);
      reloadBoth();
    } catch (err) {
      setLocalError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const renderPane = (
    side: "left" | "right",
    source: PaneSource,
    setSource: React.Dispatch<React.SetStateAction<PaneSource>>,
    data: PaneData,
    view: ReturnType<typeof activeContainerOf>,
  ) => {
    const selectValue =
      source.type === "character" ? `char:${source.savePath}` : `shared:${source.stashPath}`;
    return (
      <div className="panel-card inv-pane">
        <div className="inv-pane-controls">
          <select
            style={{ flex: 1, minWidth: 180 }}
            value={selectValue}
            onChange={(e) => {
              const val = e.target.value;
              setSelected(null);
              if (val.startsWith("char:")) {
                setSource({
                  type: "character",
                  savePath: val.slice(5),
                  subMode: source.type === "character" ? source.subMode : "bag",
                  tabIndex: 0,
                });
              } else if (val.startsWith("shared:")) {
                setSource({
                  type: "shared",
                  stashPath: val.slice(7),
                  tabIndex: 0,
                });
              }
            }}
          >
            <optgroup label="Characters (Bags & Personal Stash)">
              {characters.map((ch) => (
                <option key={ch.save_path} value={`char:${ch.save_path}`}>
                  {ch.name} (Lv {ch.level}
                  {ch.hardcore ? " · HC" : " · SC"})
                </option>
              ))}
            </optgroup>
            {sharedStashes.length > 0 && (
              <optgroup label="Shared Transfer Stashes">
                {sharedStashes.map((st) => (
                  <option key={st.stash_path} value={`shared:${st.stash_path}`}>
                    {st.label}
                    {!st.exists ? " (New)" : ""}
                  </option>
                ))}
              </optgroup>
            )}
          </select>

          {source.type === "character" && (
            <div className="btn-row" style={{ gap: 4 }}>
              <button
                type="button"
                className={source.subMode === "bag" ? "primary" : ""}
                style={{ padding: "4px 10px", fontSize: 12 }}
                onClick={() => {
                  setSelected(null);
                  setSource({ ...source, subMode: "bag", tabIndex: 0 });
                }}
              >
                Bags
              </button>
              <button
                type="button"
                className={source.subMode === "stash" ? "primary" : ""}
                style={{ padding: "4px 10px", fontSize: 12 }}
                onClick={() => {
                  setSelected(null);
                  setSource({ ...source, subMode: "stash", tabIndex: 0 });
                }}
              >
                Personal Stash
              </button>
            </div>
          )}

          <button
            type="button"
            style={{ padding: "4px 10px", fontSize: 12 }}
            disabled={gameRunning || !view.container}
            title={gameRunning ? "Close Grim Dawn before crafting" : "Craft a new item into this tab"}
            onClick={() => {
              if (view.container) {
                setCraftTarget({ container: view.container, label: view.label });
              }
            }}
          >
            + Craft Item…
          </button>
        </div>

        <div className="inv-pane-meta">
          <div className="btn-row" style={{ gap: 4 }}>
            {view.tabs.map((tab) => (
              <button
                key={tab.index}
                type="button"
                className={`gd-mini-btn ${source.tabIndex === tab.index ? "active" : ""}`}
                onClick={() => {
                  setSelected(null);
                  setSource({ ...source, tabIndex: tab.index });
                }}
              >
                {tab.label} ({tab.count})
              </button>
            ))}
          </div>
          <span className={`badge ${view.hardcore ? "err" : "ok"}`}>
            {view.hardcore ? "Hardcore" : "Softcore"}
          </span>
        </div>

        {data.loading ? (
          <div style={{ padding: 24, color: "var(--text-muted)" }}>Loading items…</div>
        ) : data.error ? (
          <div className="banner error">{data.error}</div>
        ) : view.tabs.length === 0 ? (
          <div style={{ padding: 24, color: "var(--text-muted)" }}>
            This container has no unlocked tabs yet in the save file.
          </div>
        ) : (
          <div className="inv-grid-scroll">
            <ItemGrid
              width={view.gridWidth}
              height={view.gridHeight}
              items={view.items}
              cellSize={32}
              selectedIndex={selected?.side === side ? selected.item.index : null}
              onSelect={(item) => {
                if (view.container) {
                  setSelected({
                    side,
                    container: view.container,
                    containerLabel: view.label,
                    item,
                  });
                }
              }}
            />
          </div>
        )}
      </div>
    );
  };

  const destViewForSelected =
    selected?.side === "left" ? rightView : selected?.side === "right" ? leftView : null;
  const crossModeTransfer =
    selected &&
    destViewForSelected &&
    ((selected.side === "left" ? leftView.hardcore : rightView.hardcore) !==
      destViewForSelected.hardcore);

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
      <div
        className="panel-card"
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          flexWrap: "wrap",
          gap: 10,
          padding: "10px 14px",
        }}
      >
        <div className="mode-toggle" role="group" aria-label="Inventory view mode">
          <button
            type="button"
            className={`mode-toggle-btn ${viewMode === "transfer" ? "active" : ""}`}
            onClick={() => setViewMode("transfer")}
          >
            Bags &amp; Stash Transfer
          </button>
          <button
            type="button"
            className={`mode-toggle-btn ${viewMode === "search" ? "active" : ""}`}
            onClick={() => setViewMode("search")}
          >
            Search All Characters &amp; Stashes
          </button>
        </div>
        {viewMode === "search" && searchResult && (
          <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
            Scanned {searchResult.characters_scanned} character(s) &amp;{" "}
            {searchResult.shared_stashes_scanned} shared stash(es) ·{" "}
            <strong>{searchResult.total_matches.toLocaleString()}</strong> matching item(s)
          </span>
        )}
      </div>

      {localError && (
        <div className="banner error">
          <span>{localError}</span>
          <button type="button" onClick={() => setLocalError(null)}>
            Dismiss
          </button>
        </div>
      )}

      {viewMode === "search" ? (
        <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          <div className="panel-card btn-row" style={{ flexWrap: "wrap" }}>
            <input
              type="text"
              placeholder="Search items, affixes, components, augments, or character names…"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              style={{ flex: 1, minWidth: 240 }}
              autoFocus
            />
            <select value={searchSlot} onChange={(e) => setSearchSlot(e.target.value)}>
              <option value="">All Slots</option>
              {[
                "Head",
                "Shoulders",
                "Chest",
                "Hands",
                "Legs",
                "Feet",
                "Waist",
                "Amulet",
                "Ring",
                "Medal",
                "Relic",
                "Weapon 1H",
                "Weapon 2H",
                "Shield",
                "Off-Hand",
                "Component",
                "Augment",
                "Consumable",
                "Blueprint",
              ].map((s) => (
                <option key={s} value={s}>
                  {s}
                </option>
              ))}
            </select>
            <select value={searchRarity} onChange={(e) => setSearchRarity(e.target.value)}>
              <option value="">All Rarities</option>
              {["Legendary", "Epic", "Rare", "Magical", "Common", "Quest"].map((r) => (
                <option key={r} value={r}>
                  {r}
                </option>
              ))}
            </select>
            <button type="button" onClick={() => void runGlobalSearch()} disabled={searchingAll}>
              {searchingAll ? "Scanning…" : "Refresh"}
            </button>
          </div>

          <div className="panel-card">
            {searchResult?.skipped_files && searchResult.skipped_files.length > 0 && (
              <div className="banner warn" style={{ marginBottom: 10 }}>
                <span>
                  Skipped {searchResult.skipped_files.length} unreadable save/stash file(s):{" "}
                  {searchResult.skipped_files.slice(0, 3).join("; ")}
                  {searchResult.skipped_files.length > 3 ? "…" : ""}
                </span>
              </div>
            )}
            {searchingAll && !searchResult ? (
              <p style={{ margin: 0, color: "var(--text-muted)" }}>
                Scanning all characters and shared transfer stashes…
              </p>
            ) : !searchResult || searchResult.hits.length === 0 ? (
              <p style={{ margin: 0, color: "var(--text-muted)" }}>
                No matching items found across your characters or shared stashes.
              </p>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {searchResult.hits.map((hit, idx) => (
                  <div key={`${hit.file_path}-${hit.location_label}-${hit.item_id}-${idx}`} className="cross-search-row">
                    <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0, flex: 1 }}>
                      {hit.icon_data_url ? (
                        <img
                          src={hit.icon_data_url}
                          alt=""
                          style={{
                            width: 32,
                            height: 32,
                            objectFit: "contain",
                            background: "#101218",
                            borderRadius: 4,
                            flexShrink: 0,
                          }}
                        />
                      ) : (
                        <div
                          style={{
                            width: 32,
                            height: 32,
                            borderRadius: 4,
                            background: "#101218",
                            flexShrink: 0,
                          }}
                        />
                      )}
                      <div style={{ minWidth: 0 }}>
                        <div style={{ fontWeight: 600, fontSize: 13 }}>
                          {hit.display_name}
                          {hit.stack_count > 1 ? ` ×${hit.stack_count}` : ""}
                        </div>
                        <div className="badge-row" style={{ marginTop: 3 }}>
                          <span className="badge">{hit.slot}</span>
                          <span className="badge gold">{hit.rarity}</span>
                          {hit.level_req > 0 && <span className="badge">Lv {hit.level_req}</span>}
                          {hit.component_name && <span className="badge">Comp: {hit.component_name}</span>}
                          {hit.augment_name && <span className="badge ok">Aug: {hit.augment_name}</span>}
                        </div>
                      </div>
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: 10, flexShrink: 0 }}>
                      <div style={{ textAlign: "right" }}>
                        <div style={{ fontSize: 12.5, fontWeight: 600 }}>
                          {hit.owner_name}{" "}
                          {hit.hardcore && <span className="badge err">HC</span>}
                        </div>
                        <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                          {hit.location_label}
                        </div>
                      </div>
                      {hit.source_kind !== "equipped" && (
                        <button
                          type="button"
                          onClick={() => handleOpenHitInPane(hit)}
                          title="Open this container in the Bags & Stash Transfer view"
                        >
                          Open
                        </button>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      ) : (
        <>
          <div className="panel-card inv-action-bar">
        {selected ? (
          <>
            <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0, flex: 1 }}>
              {selected.item.icon_data_url && (
                <img
                  src={selected.item.icon_data_url}
                  alt=""
                  className="skill-inspector-icon"
                  style={{ objectFit: "contain", background: "#101218" }}
                />
              )}
              <div style={{ minWidth: 0 }}>
                <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                  {selected.containerLabel} · ({selected.item.x}, {selected.item.y}) ·{" "}
                  {selected.item.width}×{selected.item.height}
                </div>
                <div style={{ fontWeight: 600, color: "var(--gold)" }}>
                  {selected.item.display_name}
                  {selected.item.stack_count > 1 ? ` ×${selected.item.stack_count}` : ""}
                </div>
                <div className="badge-row" style={{ marginTop: 4 }}>
                  {selected.item.rarity && (
                    <span className="badge gold">{selected.item.rarity}</span>
                  )}
                  {selected.item.level_req > 0 && (
                    <span className="badge">Req Lv {selected.item.level_req}</span>
                  )}
                  {selected.item.armor > 0 && (
                    <span className="badge ok">{selected.item.armor} Armor</span>
                  )}
                  {selected.item.component_name && (
                    <span className="badge">Comp: {selected.item.component_name}</span>
                  )}
                  {selected.item.augment_name && (
                    <span className="badge">Aug: {selected.item.augment_name}</span>
                  )}
                  {crossModeTransfer && (
                    <span className="badge err">Cross-Mode Transfer (HC ↔ SC)</span>
                  )}
                </div>
              </div>
            </div>

            <div className="btn-row">
              <button
                type="button"
                className="primary"
                disabled={gameRunning || busy || !destViewForSelected?.container}
                title={
                  gameRunning
                    ? "Close Grim Dawn before transferring items"
                    : `Move item to ${destViewForSelected?.label ?? "other pane"}`
                }
                onClick={() => void handleTransfer()}
              >
                {busy
                  ? "Working…"
                  : selected.side === "left"
                    ? `Transfer → ${destViewForSelected?.label ?? "Right"}`
                    : `← Transfer to ${destViewForSelected?.label ?? "Left"}`}
              </button>
              <button
                type="button"
                className="danger"
                disabled={gameRunning || busy}
                title={gameRunning ? "Close Grim Dawn before removing items" : "Delete item (backup created automatically)"}
                onClick={() => void handleRemove()}
              >
                Remove Item
              </button>
            </div>
          </>
        ) : (
          <div style={{ color: "var(--text-muted)", fontSize: 13 }}>
            Select any item in either pane to <strong>Transfer</strong> it between characters
            (including <strong>Hardcore ↔ Softcore</strong>), move between{" "}
            <strong>Personal Stash</strong> and <strong>Shared Transfer Stash</strong>, or{" "}
            <strong>Remove</strong> it. Click <strong>+ Craft Item…</strong> on either pane to
            craft any item from your local database.
          </div>
        )}
      </div>

      <div className="inv-dual-grid">
        {renderPane("left", leftSource, setLeftSource, leftData, leftView)}
        {renderPane("right", rightSource, setRightSource, rightData, rightView)}
      </div>
        </>
      )}

      {craftTarget && (
        <CraftItemModal
          destination={craftTarget.container}
          destinationLabel={craftTarget.label}
          gameRunning={gameRunning}
          crafting={busy}
          onCraft={handleCraft}
          onClose={() => setCraftTarget(null)}
        />
      )}
    </div>
  );
}
