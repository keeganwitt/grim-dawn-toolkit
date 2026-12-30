export type SaveSourceKind = "steam_cloud" | "local_documents" | "custom";

export type UpdateStatus = "update_available" | "up_to_date" | "no_releases";

export interface ReleaseCheckResult {
  current_version: string;
  status: UpdateStatus;
  latest_version: string | null;
  release_name: string | null;
  release_url: string | null;
  published_at: string | null;
  release_notes: string | null;
}

export interface SaveRootCandidate {
  kind: SaveSourceKind;
  label: string;
  path: string;
  character_count: number;
}

export interface CharacterSummary {
  id: string;
  folder_name: string;
  save_path: string;
  source_kind: SaveSourceKind;
  name: string;
  level: number;
  class_id: string;
  hardcore: boolean;
  expansion_status: number;
  file_version?: number;
  save_format_label?: string;
  block_versions?: string;
  sha256: string;
  parse_error?: string | null;
}

export interface SkillDef {
  id: string;
  name: string;
  description: string;
  mastery_index: number;
  is_mastery_bar: boolean;
  is_transmuter: boolean;
  is_modifier: boolean;
  tier: number;
  required_mastery_points: number;
  max_level: number;
  ultimate_level: number;
  dependencies: string[];
  dependency_all: boolean;
  connector_from: string | null;
  pos_x: number;
  pos_y: number;
  is_circular: boolean;
  icon_up: string | null;
  icon_down: string | null;
}

export interface MasteryDef {
  index: number;
  tree_id: string;
  name: string;
  mastery_bar_skill_id: string;
  max_mastery_level: number;
  icon: string | null;
  portrait: string | null;
  skills: SkillDef[];
}

export interface DevotionStarDef {
  index: number;
  skill_id: string;
  name: string;
  description: string;
  pos_x: number;
  pos_y: number;
  has_celestial_power: boolean;
}

export interface ConstellationDef {
  id: string;
  name: string;
  description: string;
  required_affinities: Record<string, number>;
  granted_affinities: Record<string, number>;
  stars: DevotionStarDef[];
}

export interface GameDatabase {
  game_dir: string | null;
  expansions_detected: string[];
  base_physique: number;
  base_cunning: number;
  base_spirit: number;
  attribute_points_per_click: number;
  max_devotion_points: number;
  mastery_tier_levels: number[];
  masteries: MasteryDef[];
  class_names: Record<string, string>;
  constellations: ConstellationDef[];
}

export interface RespecDraft {
  selected_masteries: number[];
  skill_ranks: Record<string, number>;
  devotion_stars: string[];
  physique_points: number;
  cunning_points: number;
  spirit_points: number;
}

export interface PointBudgets {
  earned_attribute_points: number;
  spent_attribute_points: number;
  available_attribute_points: number;
  earned_skill_points: number;
  spent_skill_points: number;
  available_skill_points: number;
  earned_devotion_points: number;
  spent_devotion_points: number;
  available_devotion_points: number;
  max_masteries_allowed: number;
}

export interface ValidationIssue {
  code: string;
  message: string;
  skill_id: string | null;
  constellation_id: string | null;
}

export interface SkillChange {
  skill_id: string;
  skill_name: string;
  mastery_name: string;
  before: number;
  after: number;
}

export interface RespecDiff {
  masteries_removed: string[];
  masteries_added: string[];
  class_name_before: string;
  class_name_after: string;
  skill_changes: SkillChange[];
  devotion_stars_removed: string[];
  devotion_stars_added: string[];
  physique_delta: number;
  cunning_delta: number;
  spirit_delta: number;
  hotbar_slots_cleared: number;
  has_changes: boolean;
}

export interface RespecPreview {
  valid: boolean;
  budgets: PointBudgets;
  affinities: Record<string, number>;
  issues: ValidationIssue[];
  diff: RespecDiff;
}

export interface BackupEntry {
  id: string;
  character_name: string;
  created_at: string;
  reason: string;
  original_sha256: string;
  size_bytes: number;
  backup_file: string;
}

export interface BootstrapPayload {
  detected_game_dirs: string[];
  active_game_dir: string | null;
  save_roots: SaveRootCandidate[];
  database: GameDatabase | null;
  startup_error: string | null;
}

export interface LoadedCharacterPayload {
  summary: CharacterSummary;
  draft: RespecDraft;
  preview: RespecPreview;
  backups: BackupEntry[];
}

export interface ApplyResultPayload {
  backup: BackupEntry;
  new_sha256: string;
  loaded: LoadedCharacterPayload;
}

export interface StatBlock {
  armor: number;
  physique: number;
  cunning: number;
  spirit: number;
  health: number;
  health_pct: number;
  energy: number;
  offensive_ability: number;
  defensive_ability: number;
  attack_speed_pct: number;
  cast_speed_pct: number;
  run_speed_pct: number;
  crit_damage_pct: number;
  resistances: Record<string, number>;
  max_resistances: Record<string, number>;
  damage_bonuses_pct: Record<string, number>;
  pet_bonuses: Record<string, number>;
  plus_all_skills: number;
  plus_mastery_skills: Record<string, number>;
  plus_skills: Record<string, number>;
  unsupported_modifiers: string[];
}

export interface ItemEntry {
  id: string;
  name: string;
  slot: string;
  rarity: string;
  level_req: number;
  physique_req: number;
  cunning_req: number;
  spirit_req: number;
  set_id: string | null;
  set_name: string | null;
  granted_skill: string | null;
  description: string;
  bitmap_path: string | null;
  icon_data_url?: string | null;
  stats: StatBlock;
}

export interface MonsterEntry {
  id: string;
  name: string;
  classification: string;
  race: string;
  min_level: number;
  max_level: number;
  base_health: number;
  offensive_ability: number;
  defensive_ability: number;
  run_speed_pct: number;
  resistances: Record<string, number>;
  skills: string[];
  is_shattered_realm: boolean;
}

export interface SrShardScale {
  shard: number;
  enemy_level_offset: number;
  health_multiplier_pct: number;
  damage_multiplier_pct: number;
  description: string;
}

export interface PetEntry {
  id: string;
  name: string;
  source_skill_id: string;
  source_skill_name: string;
  scales_with_player: boolean;
  base_health: number;
  run_speed_pct: number;
  attack_speed_pct: number;
  resistances: Record<string, number>;
  skills: string[];
}

export interface ShrineEntry {
  id: string;
  name: string;
  act: number;
  uid_hex: string | null;
  normal_active: boolean;
  elite_active: boolean;
  ultimate_active: boolean;
  normal_locked: boolean;
  elite_locked: boolean;
  ultimate_locked: boolean;
}

export interface ShrineStatusRow {
  shrine: ShrineEntry;
  normal_discovered: boolean;
  normal_restored: boolean;
  elite_discovered: boolean;
  elite_restored: boolean;
  ultimate_discovered: boolean;
  ultimate_restored: boolean;
}

export interface MapPin {
  id: string;
  name: string;
  kind: string;
  x: number;
  y: number;
}

export interface MapLabel {
  name: string;
  primary: boolean;
  x: number;
  y: number;
}

export interface MapTileInfo {
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  data_url: string;
}

export interface WorldMapPayload {
  fingerprint: string;
  tiles: MapTileInfo[];
  pins: MapPin[];
  labels: MapLabel[];
  canvas_width: number;
  canvas_height: number;
}

export interface ReferenceSummaryPayload {
  item_count: number;
  monster_count: number;
  sr_monster_count: number;
  pet_count: number;
  shrine_count: number;
  item_slots: string[];
  item_rarities: string[];
  monster_classes: string[];
  sr_scaling: SrShardScale[];
}

export interface ItemQueryResult {
  total: number;
  items: ItemEntry[];
}

export interface MonsterQueryResult {
  total: number;
  monsters: MonsterEntry[];
}

export interface PetQueryResult {
  total: number;
  pets: PetEntry[];
}

export type Difficulty = "normal" | "elite" | "ultimate";

export interface BuildInput {
  level: number;
  difficulty: Difficulty;
  draft: RespecDraft;
  equipped_items: Record<string, string>;
  slot_components?: Record<string, string>;
  slot_augments?: Record<string, string>;
}

export interface SharedBuild {
  title: string;
  input: BuildInput;
}

export interface BuildSlotSummary {
  item_id: string;
  name: string;
  rarity: string;
  level_req: number;
  armor: number;
  component_id: string | null;
  component_name: string | null;
  augment_id: string | null;
  augment_name: string | null;
  icon_data_url: string | null;
}

export interface ResistanceSummary {
  name: string;
  effective: number;
  uncapped: number;
  cap: number;
  overcap: number;
}

export interface EffectiveSkillRank {
  skill_id: string;
  skill_name: string;
  mastery_name: string;
  invested: number;
  bonus: number;
  effective: number;
  max_level: number;
  ultimate_level: number;
}

export interface CalculatedBuild {
  class_name: string;
  level: number;
  difficulty: Difficulty;
  physique: number;
  cunning: number;
  spirit: number;
  health: number;
  energy: number;
  offensive_ability: number;
  defensive_ability: number;
  total_armor: number;
  attack_speed_pct: number;
  cast_speed_pct: number;
  run_speed_pct: number;
  crit_damage_pct: number;
  resistances: ResistanceSummary[];
  damage_bonuses_pct: Record<string, number>;
  effective_skills: EffectiveSkillRank[];
  pet_bonuses: Record<string, number>;
  unsupported_modifiers: string[];
  equipped_summaries?: Record<string, BuildSlotSummary>;
}

export interface EquippedSlotView {
  slot: string;
  weapon_set: number | null;
  item_id: string | null;
  display_name: string | null;
  base_name: string | null;
  prefix_name: string | null;
  suffix_name: string | null;
  component_name: string | null;
  augment_name: string | null;
  transmute_id: string | null;
  transmute_name: string | null;
  rarity: string | null;
  level_req: number;
  armor: number;
  set_name: string | null;
  icon_data_url: string | null;
  stats: StatBlock | null;
}

export interface CharacterEquipmentOverview {
  name: string;
  class_name: string;
  level: number;
  hardcore: boolean;
  difficulty: Difficulty;
  money: number;
  tributes: number;
  play_time_seconds: number;
  deaths: number;
  kills: number;
  total_armor: number;
  physique: number;
  cunning: number;
  spirit: number;
  health: number;
  energy: number;
  use_alternate_weapons: boolean;
  slots: EquippedSlotView[];
}

export interface RenderMeshPart {
  label: string;
  slot: string;
  positions: number[];
  normals: number[];
  uvs: number[];
  indices: number[];
  transform: number[];
  base_texture_url: string | null;
  glow_texture_url: string | null;
}

export interface CharacterRenderScene {
  character_name: string;
  parts: RenderMeshPart[];
  warnings: string[];
}

export type ContainerRef =
  | { kind: "character_bag"; save_path: string; sack_index: number }
  | { kind: "character_stash"; save_path: string; page_index: number }
  | { kind: "shared_stash"; stash_path: string; page_index: number };

export interface GridItemView {
  index: number;
  x: number;
  y: number;
  width: number;
  height: number;
  item_id: string;
  display_name: string;
  base_name: string;
  prefix_name: string | null;
  suffix_name: string | null;
  component_name: string | null;
  augment_name: string | null;
  transmute_id: string | null;
  transmute_name: string | null;
  rarity: string | null;
  slot: string | null;
  level_req: number;
  armor: number;
  stack_count: number;
  set_name: string | null;
  icon_data_url: string | null;
  stats: StatBlock | null;
}

export interface InventoryBagView {
  sack_index: number;
  label: string;
  width: number;
  height: number;
  items: GridItemView[];
}

export interface StashPageView {
  page_index: number;
  label: string;
  width: number;
  height: number;
  items: GridItemView[];
}

export interface CharacterInventoryView {
  save_path: string;
  sha256: string;
  name: string;
  hardcore: boolean;
  bags: InventoryBagView[];
  personal_stash_pages: StashPageView[];
}

export interface SharedStashCandidate {
  stash_path: string;
  label: string;
  hardcore: boolean;
  exists: boolean;
}

export interface SharedStashView {
  stash_path: string;
  label: string;
  hardcore: boolean;
  exists: boolean;
  sha256: string | null;
  pages: StashPageView[];
}

export interface CraftItemRequest {
  item_id: string;
  prefix_id: string | null;
  suffix_id: string | null;
  component_id: string | null;
  augment_id: string | null;
  stack_count: number;
  seed: number | null;
}

export interface AffixOption {
  id: string;
  name: string;
  kind: string;
}

export interface InventoryMutationResult {
  message: string;
  placed_x: number | null;
  placed_y: number | null;
}

export interface InventoryActionPayload {
  result: InventoryMutationResult;
  refreshed_loaded: LoadedCharacterPayload | null;
}

export interface MusicTrack {
  id: string;
  title: string;
  expansion: string;
  arc_rel: string;
  entry_name: string;
  size_bytes: number;
  is_stinger: boolean;
}

export interface TransmogCatalogItem {
  id: string;
  name: string;
  slot: string;
  rarity: string;
  level_req: number;
  unlocked: boolean;
  icon_data_url: string | null;
}

export interface TransmogQueryResult {
  total: number;
  unlocked_in_slot: number;
  items: TransmogCatalogItem[];
}

export type FactionAlignment = "friendly" | "hostile" | "both";

export interface FactionStandingView {
  index: number;
  name: string;
  alignment: FactionAlignment;
  expansion: string;
  value: number;
  tier: string;
  unlocked: boolean;
  modified: boolean;
  positive_boost: number;
  negative_boost: number;
}

export interface FactionStandingUpdate {
  index: number;
  value: number;
}

export interface CollectionItemView {
  id: string;
  name: string;
  slot: string;
  rarity: string;
  level_req: number;
  unlocked: boolean;
  icon_data_url: string | null;
}

export interface CollectionQueryResult {
  file_path: string;
  file_exists: boolean;
  parse_warning?: string | null;
  total_in_catalog: number;
  total_unlocked: number;
  total_matched: number;
  items: CollectionItemView[];
}

export interface CrossCharItemHit {
  owner_name: string;
  hardcore: boolean;
  source_kind: "equipped" | "bag" | "personal_stash" | "shared_stash";
  location_label: string;
  file_path: string;
  container_index: number;
  item_id: string;
  display_name: string;
  prefix_name: string | null;
  suffix_name: string | null;
  component_name: string | null;
  augment_name: string | null;
  slot: string;
  rarity: string;
  level_req: number;
  stack_count: number;
  icon_data_url: string | null;
}

export interface CrossCharSearchResult {
  total_matches: number;
  characters_scanned: number;
  shared_stashes_scanned: number;
  skipped_files?: string[];
  hits: CrossCharItemHit[];
}
