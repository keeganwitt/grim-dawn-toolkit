pub mod archive;
pub mod backup;
pub mod calc;
pub mod cipher;
pub mod discovery;
pub mod error;
pub mod gamedata;
pub mod inventory;
pub mod mesh;
pub mod music;
pub mod reference;
pub mod respec;
pub mod save;
pub mod shrine_uids;
pub mod transmog;
pub mod worldmap;

pub use backup::{
    BackupEntry, BackupManager, DEFAULT_BACKUP_RETENTION, is_grim_dawn_running,
};
pub use calc::{
    BUILD_SHARE_PREFIX, BuildInput, BuildSlotSummary, CalculatedBuild, CharacterEquipmentOverview,
    Difficulty, EffectiveSkillRank, EquippedSlotView, ResistanceSummary, SharedBuild,
    build_character_equipment_overview, calculate_build, calculate_build_with_icons,
    decode_build_share_code, encode_build_share_code,
};
pub use discovery::{
    CharacterSummary, SaveRootCandidate, SaveSourceKind, detect_game_install_dirs,
    discover_save_roots, inspect_character_file, scan_characters, sha256_hex,
};
pub use error::{GdError, Result};
pub use gamedata::{ConstellationDef, DevotionStarDef, GameDatabase, MasteryDef, SkillDef};
pub use inventory::{
    AffixOption, CharacterInventoryView, ContainerRef, CraftItemRequest, GridItemView,
    InventoryBagView, InventoryMutationResult, SharedStashCandidate, SharedStashView,
    StashPageView, build_character_inventory_view, build_shared_stash_view,
    craft_item_into_container, discover_shared_stashes, query_affixes, remove_item_from_container,
    transfer_item_between_containers,
};
pub use mesh::{
    CharacterRenderScene, RenderMeshPart, build_character_render_scene,
    build_character_render_scene_with_options, build_character_render_scene_with_weapon_set,
    build_speculative_render_scene, parse_msh,
};
pub use music::{MusicTrack, export_music_track, extract_music_track_bytes, list_music_tracks};
pub use transmog::{
    TransmogCatalogItem, TransmogQueryResult, apply_transmogs_with_backup,
    load_unlocked_transmutes_for_character, parse_transmutes_bytes, query_transmog_catalog,
};
pub use reference::{
    ItemEntry, MonsterEntry, PetEntry, ReferenceDatabase, ShrineEntry, SrShardScale, StatBlock,
};
pub use respec::{
    PointBudgets, RespecDiff, RespecDraft, RespecPreview, SkillChange, ValidationIssue,
    apply_respec_to_save, speculative_budgets_for_level, validate_respec,
    validate_speculative_draft,
};
pub use save::{CharacterSave, SharedStash};
pub use worldmap::{
    MapLabel, MapPin, MapTileInfo, ShrineStatusRow, WorldMapPayload, build_shrine_checklist,
    load_world_map,
};
