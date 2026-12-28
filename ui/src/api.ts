import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AffixOption,
  ApplyResultPayload,
  BootstrapPayload,
  BuildInput,
  CalculatedBuild,
  CharacterEquipmentOverview,
  CharacterInventoryView,
  CharacterRenderScene,
  CharacterSummary,
  ContainerRef,
  CraftItemRequest,
  GameDatabase,
  InventoryActionPayload,
  ItemQueryResult,
  LoadedCharacterPayload,
  MonsterQueryResult,
  MusicTrack,
  PetQueryResult,
  ReferenceSummaryPayload,
  RespecDraft,
  RespecPreview,
  SaveSourceKind,
  SharedBuild,
  SharedStashCandidate,
  SharedStashView,
  ShrineStatusRow,
  TransmogQueryResult,
  WorldMapPayload,
} from "./types";

export const api = {
  checkGameRunning: () => invoke<boolean>("check_game_running"),

  bootstrap: () => invoke<BootstrapPayload>("bootstrap"),

  setGameDir: (gameDir: string) => invoke<GameDatabase>("set_game_dir", { gameDir }),

  listCharacters: (rootPath: string, sourceKind: SaveSourceKind) =>
    invoke<CharacterSummary[]>("list_characters", { rootPath, sourceKind }),

  loadCharacter: (savePath: string, sourceKind: SaveSourceKind) =>
    invoke<LoadedCharacterPayload>("load_character", { savePath, sourceKind }),

  previewRespec: (draft: RespecDraft) =>
    invoke<RespecPreview>("preview_respec", { draft }),

  applyRespec: (draft: RespecDraft, reason?: string) =>
    invoke<ApplyResultPayload>("apply_respec", { draft, reason: reason ?? null }),

  restoreBackup: (backupId: string) =>
    invoke<ApplyResultPayload>("restore_character_backup", { backupId }),

  getReferenceSummary: () => invoke<ReferenceSummaryPayload>("get_reference_summary"),

  queryItems: (params: {
    query: string;
    slot?: string;
    rarity?: string;
    limit?: number;
    offset?: number;
  }) =>
    invoke<ItemQueryResult>("query_items", {
      query: params.query,
      slot: params.slot || null,
      rarity: params.rarity || null,
      limit: params.limit ?? 50,
      offset: params.offset ?? 0,
    }),

  queryMonsters: (params: {
    query: string;
    classification?: string;
    shatteredRealm: boolean;
    limit?: number;
    offset?: number;
  }) =>
    invoke<MonsterQueryResult>("query_monsters", {
      query: params.query,
      classification: params.classification || null,
      shatteredRealm: params.shatteredRealm,
      limit: params.limit ?? 50,
      offset: params.offset ?? 0,
    }),

  queryPets: (params: { query: string; limit?: number; offset?: number }) =>
    invoke<PetQueryResult>("query_pets", {
      query: params.query,
      limit: params.limit ?? 50,
      offset: params.offset ?? 0,
    }),

  getShrineChecklist: () => invoke<ShrineStatusRow[]>("get_shrine_checklist"),

  getWorldMap: () => invoke<WorldMapPayload>("get_world_map"),

  getCharacterBuildInput: () => invoke<BuildInput>("get_character_build_input"),

  encodeBuildCode: (title: string, input: BuildInput) =>
    invoke<string>("encode_build_code", { title, input }),

  decodeBuildCode: (code: string) => invoke<SharedBuild>("decode_build_code", { code }),

  previewSpeculativeBuild: (level: number, draft: RespecDraft) =>
    invoke<RespecPreview>("preview_speculative_build", { level, draft }),

  calculateBuildSheet: (input: BuildInput) =>
    invoke<CalculatedBuild>("calculate_build_sheet", { input }),

  getCharacterEquipment: () => invoke<CharacterEquipmentOverview>("get_character_equipment"),

  getCharacterRenderScene: (
    weaponSet?: 1 | 2,
    transmuteOverrides?: Record<string, string | null>,
  ) =>
    invoke<CharacterRenderScene>("get_character_render_scene", {
      weaponSet: weaponSet ?? null,
      transmuteOverrides: transmuteOverrides ?? null,
    }),

  getSpeculativeRenderScene: (isMale: boolean, equippedItems: Record<string, string>) =>
    invoke<CharacterRenderScene>("get_speculative_render_scene", {
      isMale,
      equippedItems,
    }),

  queryTransmogs: (params: {
    slot: string;
    query: string;
    rarity?: string;
    unlockedFilter?: "all" | "unlocked" | "locked";
    limit?: number;
    offset?: number;
  }) =>
    invoke<TransmogQueryResult>("query_transmogs", {
      slot: params.slot,
      query: params.query,
      rarity: params.rarity || null,
      unlockedFilter: params.unlockedFilter || "all",
      limit: params.limit ?? 36,
      offset: params.offset ?? 0,
    }),

  applyTransmogs: (changes: Record<string, string | null>) =>
    invoke<ApplyResultPayload>("apply_transmogs", { changes }),

  getCharacterInventory: (savePath?: string) =>
    invoke<CharacterInventoryView>("get_character_inventory", {
      savePath: savePath ?? null,
    }),

  listSharedStashes: (saveRoot: string) =>
    invoke<SharedStashCandidate[]>("list_shared_stashes", { saveRoot }),

  getSharedStash: (stashPath: string) =>
    invoke<SharedStashView>("get_shared_stash", { stashPath }),

  queryAffixes: (params: { kind?: "prefix" | "suffix"; query: string; limit?: number }) =>
    invoke<AffixOption[]>("query_affixes_cmd", {
      kind: params.kind ?? null,
      query: params.query,
      limit: params.limit ?? 60,
    }),

  removeInventoryItem: (container: ContainerRef, itemIndex: number) =>
    invoke<InventoryActionPayload>("remove_inventory_item", { container, itemIndex }),

  craftInventoryItem: (dest: ContainerRef, req: CraftItemRequest) =>
    invoke<InventoryActionPayload>("craft_inventory_item", { dest, req }),

  transferInventoryItem: (source: ContainerRef, itemIndex: number, dest: ContainerRef) =>
    invoke<InventoryActionPayload>("transfer_inventory_item", { source, itemIndex, dest }),

  renameCharacter: (newName: string) =>
    invoke<ApplyResultPayload>("rename_character", { newName }),

  listSoundtrackTracks: () => invoke<MusicTrack[]>("list_soundtrack_tracks"),

  loadSoundtrackTrack: (arcRel: string, entryName: string) =>
    invoke<ArrayBuffer>("load_soundtrack_track", { arcRel, entryName }),

  exportSoundtrackTrack: (arcRel: string, entryName: string, destPath: string) =>
    invoke<number>("export_soundtrack_track", { arcRel, entryName, destPath }),

  pickSaveOggPath: async (defaultFileName: string): Promise<string | null> => {
    const selected = await save({
      title: "Export Soundtrack Track (.ogg)",
      defaultPath: defaultFileName,
      filters: [{ name: "Ogg Vorbis Audio", extensions: ["ogg"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  pickDirectory: async (title: string): Promise<string | null> => {
    const selected = await open({
      directory: true,
      multiple: false,
      title,
    });
    return typeof selected === "string" ? selected : null;
  },
};
