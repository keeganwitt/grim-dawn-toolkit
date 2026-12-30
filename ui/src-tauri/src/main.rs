#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod updates;
mod window_state;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gd_core::backup::{
    BackupEntry, BackupManager, DEFAULT_BACKUP_RETENTION, is_grim_dawn_running,
};
use gd_core::calc::{
    BuildInput, CalculatedBuild, CharacterEquipmentOverview, SharedBuild,
    build_character_equipment_overview, calculate_build_with_icons, decode_build_share_code,
    encode_build_share_code,
};
use gd_core::character_ops::{
    CloneCharacterRequest, CreateCharacterRequest, CreateFromBuildRequest, clone_character,
    create_character_from_build, create_new_character, update_character_currency,
};
use gd_core::collections::{
    CollectionQueryResult, query_blueprints_collection, query_illusions_collection,
    set_blueprint_unlocked_with_backup, set_illusion_unlocked_with_backup,
    unlock_all_blueprints_with_backup, unlock_all_illusions_with_backup,
};
use gd_core::discovery::{
    CharacterSummary, SaveRootCandidate, SaveSourceKind, detect_game_install_dirs,
    discover_save_roots, inspect_character_file, scan_characters,
};
use gd_core::factions::{
    FactionStandingUpdate, FactionStandingView, apply_faction_updates_with_backup,
    get_character_factions,
};
use gd_core::gamedata::GameDatabase;
use gd_core::inventory::{
    AffixOption, CharacterInventoryView, ContainerRef, CraftItemRequest, CrossCharSearchResult,
    InventoryMutationResult, SharedStashCandidate, SharedStashView, build_character_inventory_view,
    build_shared_stash_view, craft_item_into_container, discover_shared_stashes, query_affixes,
    remove_item_from_container, search_all_inventories, transfer_item_between_containers,
};
use gd_core::mesh::{
    CharacterRenderScene, build_character_render_scene_with_options, build_speculative_render_scene,
};
use gd_core::music::{MusicTrack, export_music_track, extract_music_track_bytes, list_music_tracks};
use gd_core::transmog::{
    TransmogQueryResult, apply_transmogs_with_backup, load_unlocked_transmutes_for_character,
    query_transmog_catalog,
};
use gd_core::reference::{ItemEntry, MonsterEntry, PetEntry, ReferenceDatabase, SrShardScale};
use gd_core::respec::{
    RespecDraft, RespecPreview, apply_respec_to_save, validate_respec, validate_speculative_draft,
};
use gd_core::save::CharacterSave;
use gd_core::worldmap::{ShrineStatusRow, WorldMapPayload, build_shrine_checklist, load_world_map};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone)]
struct AppState {
    game_dir: Arc<Mutex<Option<PathBuf>>>,
    db: Arc<Mutex<Option<GameDatabase>>>,
    ref_db: Arc<Mutex<Option<ReferenceDatabase>>>,
    world_map: Arc<Mutex<Option<WorldMapPayload>>>,
    loaded_character: Arc<Mutex<Option<LoadedCharacterInternal>>>,
    backup_root: PathBuf,
    cache_root: PathBuf,
}

#[derive(Clone)]
struct LoadedCharacterInternal {
    summary: CharacterSummary,
    save: CharacterSave,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LoadingProgressPayload {
    scope: String,
    percent: u8,
    message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BootstrapPayload {
    detected_game_dirs: Vec<PathBuf>,
    active_game_dir: Option<PathBuf>,
    save_roots: Vec<SaveRootCandidate>,
    database: Option<GameDatabase>,
    startup_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LoadedCharacterPayload {
    summary: CharacterSummary,
    draft: RespecDraft,
    preview: RespecPreview,
    backups: Vec<BackupEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ApplyResultPayload {
    backup: BackupEntry,
    new_sha256: String,
    loaded: LoadedCharacterPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReferenceSummaryPayload {
    item_count: usize,
    monster_count: usize,
    sr_monster_count: usize,
    pet_count: usize,
    shrine_count: usize,
    item_slots: Vec<String>,
    item_rarities: Vec<String>,
    monster_classes: Vec<String>,
    sr_scaling: Vec<SrShardScale>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ItemQueryResult {
    total: usize,
    items: Vec<ItemEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MonsterQueryResult {
    total: usize,
    monsters: Vec<MonsterEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PetQueryResult {
    total: usize,
    pets: Vec<PetEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InventoryActionPayload {
    result: InventoryMutationResult,
    refreshed_loaded: Option<LoadedCharacterPayload>,
}

fn emit_progress(app: &AppHandle, scope: &str, percent: u8, message: &str) {
    let _ = app.emit(
        "loading-progress",
        LoadingProgressPayload {
            scope: scope.to_string(),
            percent,
            message: message.to_string(),
        },
    );
}

fn backup_manager(backup_root: &PathBuf) -> BackupManager {
    BackupManager::new(backup_root.clone(), DEFAULT_BACKUP_RETENTION)
}

async fn ensure_ref_db(app: &AppHandle, state: &AppState) -> Result<ReferenceDatabase, String> {
    if let Some(existing) = state.ref_db.lock().unwrap().clone() {
        return Ok(existing);
    }
    let game_dir = state
        .game_dir
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Select a Grim Dawn install folder first.".to_string())?;
    let cache_root = state.cache_root.clone();
    let app_handle = app.clone();
    let ref_db_slot = state.ref_db.clone();

    emit_progress(
        &app_handle,
        "reference",
        15,
        "Indexing local Grim Dawn items, monsters, Shattered Realm, pets, and shrines…",
    );

    let built = tauri::async_runtime::spawn_blocking(move || {
        ReferenceDatabase::load_or_build(&game_dir, Some(&cache_root)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    emit_progress(&app_handle, "reference", 100, "Reference databases ready");
    *ref_db_slot.lock().unwrap() = Some(built.clone());
    Ok(built)
}

#[tauri::command]
async fn check_game_running() -> bool {
    tauri::async_runtime::spawn_blocking(is_grim_dawn_running)
        .await
        .unwrap_or(false)
}

#[tauri::command]
async fn bootstrap(app: AppHandle, state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let state = state.inner().clone();
    let app_handle = app.clone();

    tauri::async_runtime::spawn_blocking(move || {
        emit_progress(&app_handle, "bootstrap", 2, "Detecting Grim Dawn install and save folders…");
        let detected_game_dirs = detect_game_install_dirs();
        let save_roots = discover_save_roots();

        let mut active_game_dir = None;
        let mut database = None;
        let mut startup_error = None;

        if let Some(first_dir) = detected_game_dirs.first() {
            let app_for_cb = app_handle.clone();
            match GameDatabase::load_or_build_with_progress(
                first_dir,
                Some(&state.cache_root),
                move |pct, msg| emit_progress(&app_for_cb, "bootstrap", pct, msg),
            ) {
                Ok(db) => {
                    active_game_dir = Some(first_dir.clone());
                    *state.game_dir.lock().unwrap() = Some(first_dir.clone());
                    *state.db.lock().unwrap() = Some(db.clone());
                    database = Some(db);
                }
                Err(err) => {
                    startup_error = Some(err.to_string());
                }
            }
        } else {
            emit_progress(&app_handle, "bootstrap", 100, "No Grim Dawn install auto-detected");
        }

        Ok(BootstrapPayload {
            detected_game_dirs,
            active_game_dir,
            save_roots,
            database,
            startup_error,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_game_dir(
    app: AppHandle,
    game_dir: String,
    state: State<'_, AppState>,
) -> Result<GameDatabase, String> {
    let state = state.inner().clone();
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = PathBuf::from(&game_dir);
        let app_for_cb = app_handle.clone();
        let db = GameDatabase::load_or_build_with_progress(
            &path,
            Some(&state.cache_root),
            move |pct, msg| emit_progress(&app_for_cb, "bootstrap", pct, msg),
        )
        .map_err(|e| e.to_string())?;
        *state.game_dir.lock().unwrap() = Some(path);
        *state.db.lock().unwrap() = Some(db.clone());
        *state.ref_db.lock().unwrap() = None;
        *state.world_map.lock().unwrap() = None;
        Ok(db)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_characters(
    root_path: String,
    source_kind: SaveSourceKind,
) -> Result<Vec<CharacterSummary>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        scan_characters(root_path, source_kind).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn load_character(
    save_path: String,
    source_kind: SaveSourceKind,
    state: State<'_, AppState>,
) -> Result<LoadedCharacterPayload, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| {
                "Select a Grim Dawn install folder before loading a character.".to_string()
            })?;
        let path = PathBuf::from(&save_path);
        let summary = inspect_character_file(&path, source_kind).map_err(|e| e.to_string())?;
        let save = CharacterSave::from_file(&path).map_err(|e| e.to_string())?;
        let draft = RespecDraft::from_character(&save, &db);
        let preview = validate_respec(&save, &draft, &db);
        let backups = backup_manager(&state.backup_root)
            .list_backups(&path)
            .map_err(|e| e.to_string())?;

        *state.loaded_character.lock().unwrap() = Some(LoadedCharacterInternal {
            summary: summary.clone(),
            save,
        });

        Ok(LoadedCharacterPayload {
            summary,
            draft,
            preview,
            backups,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn preview_respec(draft: RespecDraft, state: State<'_, AppState>) -> Result<RespecPreview, String> {
    let db = state
        .db
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Game database not loaded.".to_string())?;
    let guard = state.loaded_character.lock().unwrap();
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "No character is currently loaded.".to_string())?;
    Ok(validate_respec(&loaded.save, &draft, &db))
}

#[tauri::command]
async fn apply_respec(
    draft: RespecDraft,
    reason: Option<String>,
    state: State<'_, AppState>,
) -> Result<ApplyResultPayload, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Game database not loaded.".to_string())?;
        let (summary, source_save) = {
            let guard = state.loaded_character.lock().unwrap();
            let loaded = guard
                .as_ref()
                .ok_or_else(|| "No character is currently loaded.".to_string())?;
            (loaded.summary.clone(), loaded.save.clone())
        };

        let updated = apply_respec_to_save(&source_save, &draft, &db).map_err(|e| e.to_string())?;
        let note = reason.unwrap_or_else(|| "Pre-apply automatic backup".to_string());
        let (backup, new_sha256) = backup_manager(&state.backup_root)
            .apply_save_with_backup(&summary.save_path, &summary.sha256, &updated, &note)
            .map_err(|e| e.to_string())?;

        let refreshed_summary = inspect_character_file(&summary.save_path, summary.source_kind)
            .map_err(|e| e.to_string())?;
        let refreshed_save =
            CharacterSave::from_file(&summary.save_path).map_err(|e| e.to_string())?;
        let refreshed_draft = RespecDraft::from_character(&refreshed_save, &db);
        let refreshed_preview = validate_respec(&refreshed_save, &refreshed_draft, &db);
        let backups = backup_manager(&state.backup_root)
            .list_backups(&summary.save_path)
            .map_err(|e| e.to_string())?;

        *state.loaded_character.lock().unwrap() = Some(LoadedCharacterInternal {
            summary: refreshed_summary.clone(),
            save: refreshed_save,
        });

        Ok(ApplyResultPayload {
            backup,
            new_sha256,
            loaded: LoadedCharacterPayload {
                summary: refreshed_summary,
                draft: refreshed_draft,
                preview: refreshed_preview,
                backups,
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn restore_character_backup(
    backup_id: String,
    state: State<'_, AppState>,
) -> Result<ApplyResultPayload, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Game database not loaded.".to_string())?;
        let summary = {
            let guard = state.loaded_character.lock().unwrap();
            let loaded = guard
                .as_ref()
                .ok_or_else(|| "No character is currently loaded.".to_string())?;
            loaded.summary.clone()
        };

        let (backup, new_sha256) = backup_manager(&state.backup_root)
            .restore_backup(&summary.save_path, &summary.sha256, &backup_id)
            .map_err(|e| e.to_string())?;

        let refreshed_summary = inspect_character_file(&summary.save_path, summary.source_kind)
            .map_err(|e| e.to_string())?;
        let refreshed_save =
            CharacterSave::from_file(&summary.save_path).map_err(|e| e.to_string())?;
        let refreshed_draft = RespecDraft::from_character(&refreshed_save, &db);
        let refreshed_preview = validate_respec(&refreshed_save, &refreshed_draft, &db);
        let backups = backup_manager(&state.backup_root)
            .list_backups(&summary.save_path)
            .map_err(|e| e.to_string())?;

        *state.loaded_character.lock().unwrap() = Some(LoadedCharacterInternal {
            summary: refreshed_summary.clone(),
            save: refreshed_save,
        });

        Ok(ApplyResultPayload {
            backup,
            new_sha256,
            loaded: LoadedCharacterPayload {
                summary: refreshed_summary,
                draft: refreshed_draft,
                preview: refreshed_preview,
                backups,
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_reference_summary(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ReferenceSummaryPayload, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let mut slots: Vec<String> = ref_db.items.iter().map(|i| i.slot.clone()).collect();
    slots.sort();
    slots.dedup();
    let mut rarities: Vec<String> = ref_db.items.iter().map(|i| i.rarity.clone()).collect();
    rarities.sort();
    rarities.dedup();
    let mut classes: Vec<String> = ref_db
        .monsters
        .iter()
        .chain(ref_db.sr_monsters.iter())
        .map(|m| m.classification.clone())
        .collect();
    classes.sort();
    classes.dedup();

    Ok(ReferenceSummaryPayload {
        item_count: ref_db.items.len(),
        monster_count: ref_db.monsters.len(),
        sr_monster_count: ref_db.sr_monsters.len(),
        pet_count: ref_db.pets.len(),
        shrine_count: ref_db.shrines.len(),
        item_slots: slots,
        item_rarities: rarities,
        monster_classes: classes,
        sr_scaling: ref_db.sr_scaling,
    })
}

#[tauri::command]
async fn query_items(
    app: AppHandle,
    query: String,
    slot: Option<String>,
    rarity: Option<String>,
    limit: usize,
    offset: usize,
    state: State<'_, AppState>,
) -> Result<ItemQueryResult, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let q = query.trim().to_ascii_lowercase();
    let filtered: Vec<&ItemEntry> = ref_db
        .items
        .iter()
        .filter(|item| {
            if let Some(ref s) = slot
                && !s.is_empty()
                && item.slot != *s
            {
                return false;
            }
            if let Some(ref r) = rarity
                && !r.is_empty()
                && item.rarity != *r
            {
                return false;
            }
            if !q.is_empty() {
                let name_hit = item.name.to_ascii_lowercase().contains(&q);
                let set_hit = item
                    .set_name
                    .as_deref()
                    .is_some_and(|s| s.to_ascii_lowercase().contains(&q));
                let id_hit = item.id.contains(&q);
                if !(name_hit || set_hit || id_hit) {
                    return false;
                }
            }
            true
        })
        .collect();

    let total = filtered.len();
    let mut items: Vec<ItemEntry> = filtered
        .into_iter()
        .skip(offset)
        .take(limit.min(200))
        .cloned()
        .collect();

    let game_dir = state.game_dir.lock().unwrap().clone();
    if let Some(dir) = game_dir {
        items = tauri::async_runtime::spawn_blocking(move || {
            let mut wanted = std::collections::HashSet::new();
            for item in &items {
                if let Some(ref bmp) = item.bitmap_path {
                    wanted.insert(bmp.clone());
                }
            }
            if !wanted.is_empty() {
                let icons = gd_core::archive::load_tex_icons_as_data_urls(
                    &dir,
                    &gd_core::archive::ITEM_ARC_LAYERS,
                    &wanted,
                );
                for item in &mut items {
                    if let Some(ref bmp) = item.bitmap_path {
                        item.icon_data_url = icons.get(bmp).cloned();
                    }
                }
            }
            items
        })
        .await
        .map_err(|e| e.to_string())?;
    }

    Ok(ItemQueryResult { total, items })
}

#[tauri::command]
async fn query_monsters(
    app: AppHandle,
    query: String,
    classification: Option<String>,
    shattered_realm: bool,
    limit: usize,
    offset: usize,
    state: State<'_, AppState>,
) -> Result<MonsterQueryResult, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let source = if shattered_realm {
        &ref_db.sr_monsters
    } else {
        &ref_db.monsters
    };
    let q = query.trim().to_ascii_lowercase();
    let filtered: Vec<&MonsterEntry> = source
        .iter()
        .filter(|m| {
            if let Some(ref cls) = classification
                && !cls.is_empty()
                && m.classification != *cls
            {
                return false;
            }
            if !q.is_empty()
                && !m.name.to_ascii_lowercase().contains(&q)
                && !m.race.to_ascii_lowercase().contains(&q)
                && !m.id.contains(&q)
            {
                return false;
            }
            true
        })
        .collect();

    let total = filtered.len();
    let monsters = filtered
        .into_iter()
        .skip(offset)
        .take(limit.min(200))
        .cloned()
        .collect();
    Ok(MonsterQueryResult { total, monsters })
}

#[tauri::command]
async fn query_pets(
    app: AppHandle,
    query: String,
    limit: usize,
    offset: usize,
    state: State<'_, AppState>,
) -> Result<PetQueryResult, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let q = query.trim().to_ascii_lowercase();
    let filtered: Vec<&PetEntry> = ref_db
        .pets
        .iter()
        .filter(|p| {
            q.is_empty()
                || p.name.to_ascii_lowercase().contains(&q)
                || p.source_skill_name.to_ascii_lowercase().contains(&q)
        })
        .collect();
    let total = filtered.len();
    let pets = filtered
        .into_iter()
        .skip(offset)
        .take(limit.min(200))
        .cloned()
        .collect();
    Ok(PetQueryResult { total, pets })
}

#[tauri::command]
async fn get_shrine_checklist(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<ShrineStatusRow>, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let guard = state.loaded_character.lock().unwrap();
    let save = guard.as_ref().map(|l| &l.save);
    Ok(build_shrine_checklist(&ref_db.shrines, save))
}

#[tauri::command]
async fn get_world_map(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<WorldMapPayload, String> {
    if let Some(existing) = state.world_map.lock().unwrap().clone() {
        return Ok(existing);
    }
    let game_dir = state
        .game_dir
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Select a Grim Dawn install folder first.".to_string())?;
    let cache_root = state.cache_root.clone();
    let world_map_slot = state.world_map.clone();
    let app_handle = app.clone();

    emit_progress(
        &app_handle,
        "worldmap",
        20,
        "Decoding local UI.arc world map tiles…",
    );
    let loaded = tauri::async_runtime::spawn_blocking(move || {
        load_world_map(&game_dir, Some(&cache_root)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    emit_progress(&app_handle, "worldmap", 100, "World map ready");
    *world_map_slot.lock().unwrap() = Some(loaded.clone());
    Ok(loaded)
}

#[tauri::command]
fn get_character_build_input(state: State<'_, AppState>) -> Result<BuildInput, String> {
    let db = state
        .db
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Game database not loaded.".to_string())?;
    let guard = state.loaded_character.lock().unwrap();
    let loaded = guard
        .as_ref()
        .ok_or_else(|| "No character is currently loaded.".to_string())?;
    Ok(BuildInput::from_character(&loaded.save, &db))
}

#[tauri::command]
fn encode_build_code(title: String, input: BuildInput) -> Result<String, String> {
    encode_build_share_code(&SharedBuild { title, input }).map_err(|e| e.to_string())
}

#[tauri::command]
fn decode_build_code(code: String) -> Result<SharedBuild, String> {
    decode_build_share_code(&code).map_err(|e| e.to_string())
}

#[tauri::command]
fn preview_speculative_build(
    level: u32,
    draft: RespecDraft,
    state: State<'_, AppState>,
) -> Result<RespecPreview, String> {
    let db = state
        .db
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Game database not loaded.".to_string())?;
    Ok(validate_speculative_draft(level, &draft, &db))
}

#[tauri::command]
async fn calculate_build_sheet(
    app: AppHandle,
    input: BuildInput,
    state: State<'_, AppState>,
) -> Result<CalculatedBuild, String> {
    let db = state
        .db
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Game database not loaded.".to_string())?;
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || {
        Ok(calculate_build_with_icons(
            &input,
            &db,
            &ref_db,
            game_dir.as_deref(),
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_character_equipment(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CharacterEquipmentOverview, String> {
    let db = state
        .db
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Game database not loaded.".to_string())?;
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    let save = {
        let guard = state.loaded_character.lock().unwrap();
        guard
            .as_ref()
            .ok_or_else(|| "No character is currently loaded.".to_string())?
            .save
            .clone()
    };

    tauri::async_runtime::spawn_blocking(move || {
        Ok(build_character_equipment_overview(
            &save,
            &db,
            &ref_db,
            game_dir.as_deref(),
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_character_render_scene(
    weapon_set: Option<u8>,
    transmute_overrides: Option<HashMap<String, Option<String>>>,
    state: State<'_, AppState>,
) -> Result<CharacterRenderScene, String> {
    let game_dir = state
        .game_dir
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Select a Grim Dawn install folder first.".to_string())?;
    let save = {
        let guard = state.loaded_character.lock().unwrap();
        guard
            .as_ref()
            .ok_or_else(|| "No character is currently loaded.".to_string())?
            .save
            .clone()
    };

    tauri::async_runtime::spawn_blocking(move || {
        build_character_render_scene_with_options(
            &save,
            &game_dir,
            weapon_set,
            transmute_overrides.as_ref(),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_speculative_render_scene(
    is_male: bool,
    equipped_items: BTreeMap<String, String>,
    state: State<'_, AppState>,
) -> Result<CharacterRenderScene, String> {
    let game_dir = state
        .game_dir
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Select a Grim Dawn install folder first.".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        build_speculative_render_scene(is_male, &equipped_items, &game_dir)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn query_transmogs(
    app: AppHandle,
    slot: String,
    query: String,
    rarity: Option<String>,
    unlocked_filter: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
    state: State<'_, AppState>,
) -> Result<TransmogQueryResult, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    let loaded_info = {
        let guard = state.loaded_character.lock().unwrap();
        guard
            .as_ref()
            .map(|l| (l.summary.save_path.clone(), l.summary.hardcore))
    };

    tauri::async_runtime::spawn_blocking(move || {
        let unlocked = loaded_info
            .map(|(path, hc)| load_unlocked_transmutes_for_character(&path, hc))
            .unwrap_or_default();
        Ok(query_transmog_catalog(
            &slot,
            &query,
            rarity.as_deref(),
            unlocked_filter.as_deref(),
            limit.unwrap_or(36),
            offset.unwrap_or(0),
            &ref_db,
            &unlocked,
            game_dir.as_deref(),
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn apply_transmogs(
    changes: BTreeMap<String, Option<String>>,
    state: State<'_, AppState>,
) -> Result<ApplyResultPayload, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Game database not loaded.".to_string())?;
        let summary = {
            let guard = state.loaded_character.lock().unwrap();
            guard
                .as_ref()
                .ok_or_else(|| "No character is currently loaded.".to_string())?
                .summary
                .clone()
        };

        let (backup, new_sha256) = apply_transmogs_with_backup(
            &summary.save_path,
            &summary.sha256,
            &changes,
            &backup_manager(&state.backup_root),
        )
        .map_err(|e| e.to_string())?;

        let refreshed_summary = inspect_character_file(&summary.save_path, summary.source_kind)
            .map_err(|e| e.to_string())?;
        let refreshed_save =
            CharacterSave::from_file(&summary.save_path).map_err(|e| e.to_string())?;
        let refreshed_draft = RespecDraft::from_character(&refreshed_save, &db);
        let refreshed_preview = validate_respec(&refreshed_save, &refreshed_draft, &db);
        let backups = backup_manager(&state.backup_root)
            .list_backups(&summary.save_path)
            .map_err(|e| e.to_string())?;

        *state.loaded_character.lock().unwrap() = Some(LoadedCharacterInternal {
            summary: refreshed_summary.clone(),
            save: refreshed_save,
        });

        Ok(ApplyResultPayload {
            backup,
            new_sha256,
            loaded: LoadedCharacterPayload {
                summary: refreshed_summary,
                draft: refreshed_draft,
                preview: refreshed_preview,
                backups,
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn container_save_path(c: &ContainerRef) -> Option<&PathBuf> {
    match c {
        ContainerRef::CharacterBag { save_path, .. }
        | ContainerRef::CharacterStash { save_path, .. } => Some(save_path),
        ContainerRef::SharedStash { .. } => None,
    }
}

fn refresh_loaded_if_affected(
    state: &AppState,
    affected_paths: &[&PathBuf],
) -> Result<Option<LoadedCharacterPayload>, String> {
    let current_summary = {
        let guard = state.loaded_character.lock().unwrap();
        guard.as_ref().map(|l| l.summary.clone())
    };
    let Some(summary) = current_summary else {
        return Ok(None);
    };
    let matches = affected_paths.iter().any(|p| {
        p.to_string_lossy()
            .eq_ignore_ascii_case(&summary.save_path.to_string_lossy())
    });
    if !matches {
        return Ok(None);
    }
    let db = state
        .db
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Game database not loaded.".to_string())?;
    let refreshed_summary = inspect_character_file(&summary.save_path, summary.source_kind)
        .map_err(|e| e.to_string())?;
    let refreshed_save =
        CharacterSave::from_file(&summary.save_path).map_err(|e| e.to_string())?;
    let refreshed_draft = RespecDraft::from_character(&refreshed_save, &db);
    let refreshed_preview = validate_respec(&refreshed_save, &refreshed_draft, &db);
    let backups = backup_manager(&state.backup_root)
        .list_backups(&summary.save_path)
        .map_err(|e| e.to_string())?;

    *state.loaded_character.lock().unwrap() = Some(LoadedCharacterInternal {
        summary: refreshed_summary.clone(),
        save: refreshed_save,
    });

    Ok(Some(LoadedCharacterPayload {
        summary: refreshed_summary,
        draft: refreshed_draft,
        preview: refreshed_preview,
        backups,
    }))
}

#[tauri::command]
async fn get_character_inventory(
    app: AppHandle,
    save_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<CharacterInventoryView, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    let target_path = if let Some(p) = save_path {
        PathBuf::from(p)
    } else {
        let guard = state.loaded_character.lock().unwrap();
        guard
            .as_ref()
            .ok_or_else(|| "No character is currently loaded.".to_string())?
            .summary
            .save_path
            .clone()
    };

    tauri::async_runtime::spawn_blocking(move || {
        build_character_inventory_view(&target_path, &ref_db, game_dir.as_deref())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_shared_stashes(save_root: String) -> Vec<SharedStashCandidate> {
    discover_shared_stashes(&PathBuf::from(save_root))
}

#[tauri::command]
async fn get_shared_stash(
    app: AppHandle,
    stash_path: String,
    state: State<'_, AppState>,
) -> Result<SharedStashView, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    let path = PathBuf::from(stash_path);

    tauri::async_runtime::spawn_blocking(move || {
        build_shared_stash_view(&path, &ref_db, game_dir.as_deref()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn query_affixes_cmd(
    app: AppHandle,
    kind: Option<String>,
    query: String,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<AffixOption>, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    Ok(query_affixes(&ref_db, kind.as_deref(), &query, limit.unwrap_or(60)))
}

#[tauri::command]
async fn remove_inventory_item(
    container: ContainerRef,
    item_index: usize,
    state: State<'_, AppState>,
) -> Result<InventoryActionPayload, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mgr = backup_manager(&state.backup_root);
        let result = remove_item_from_container(&container, item_index, &mgr)
            .map_err(|e| e.to_string())?;
        let mut affected = Vec::new();
        if let Some(p) = container_save_path(&container) {
            affected.push(p);
        }
        let refreshed_loaded = refresh_loaded_if_affected(&state, &affected)?;
        Ok(InventoryActionPayload {
            result,
            refreshed_loaded,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn craft_inventory_item(
    app: AppHandle,
    dest: ContainerRef,
    req: CraftItemRequest,
    state: State<'_, AppState>,
) -> Result<InventoryActionPayload, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mgr = backup_manager(&state.backup_root);
        let result = craft_item_into_container(&dest, &req, &ref_db, game_dir.as_deref(), &mgr)
            .map_err(|e| e.to_string())?;
        let mut affected = Vec::new();
        if let Some(p) = container_save_path(&dest) {
            affected.push(p);
        }
        let refreshed_loaded = refresh_loaded_if_affected(&state, &affected)?;
        Ok(InventoryActionPayload {
            result,
            refreshed_loaded,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn transfer_inventory_item(
    app: AppHandle,
    source: ContainerRef,
    item_index: usize,
    dest: ContainerRef,
    state: State<'_, AppState>,
) -> Result<InventoryActionPayload, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mgr = backup_manager(&state.backup_root);
        let result = transfer_item_between_containers(
            &source,
            item_index,
            &dest,
            &ref_db,
            game_dir.as_deref(),
            &mgr,
        )
        .map_err(|e| e.to_string())?;
        let mut affected = Vec::new();
        if let Some(p) = container_save_path(&source) {
            affected.push(p);
        }
        if let Some(p) = container_save_path(&dest) {
            affected.push(p);
        }
        let refreshed_loaded = refresh_loaded_if_affected(&state, &affected)?;
        Ok(InventoryActionPayload {
            result,
            refreshed_loaded,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn clone_character_cmd(
    source_save_path: String,
    source_kind: SaveSourceKind,
    new_name: String,
    hardcore: Option<bool>,
    is_male: Option<bool>,
    copy_world_progress: bool,
    state: State<'_, AppState>,
) -> Result<CharacterSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let req = CloneCharacterRequest {
            source_save_path: PathBuf::from(source_save_path),
            new_name,
            hardcore,
            is_male,
            copy_world_progress,
        };
        let dest = clone_character(&req, &backup_manager(&state.backup_root))
            .map_err(|e| e.to_string())?;
        inspect_character_file(&dest, source_kind).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn create_new_character_cmd(
    save_root: String,
    source_kind: SaveSourceKind,
    name: String,
    is_male: bool,
    hardcore: bool,
    level: u32,
    state: State<'_, AppState>,
) -> Result<CharacterSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Game database not loaded.".to_string())?;
        let req = CreateCharacterRequest {
            name,
            is_male,
            hardcore,
            level,
        };
        let dest = create_new_character(
            &PathBuf::from(save_root),
            &req,
            &db,
            &backup_manager(&state.backup_root),
        )
        .map_err(|e| e.to_string())?;
        inspect_character_file(&dest, source_kind).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn create_character_from_build_cmd(
    save_root: String,
    source_kind: SaveSourceKind,
    name: String,
    is_male: bool,
    hardcore: bool,
    build: BuildInput,
    state: State<'_, AppState>,
) -> Result<CharacterSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Game database not loaded.".to_string())?;
        let req = CreateFromBuildRequest {
            name,
            is_male,
            hardcore,
            build,
        };
        let dest = create_character_from_build(
            &PathBuf::from(save_root),
            &req,
            &db,
            &backup_manager(&state.backup_root),
        )
        .map_err(|e| e.to_string())?;
        inspect_character_file(&dest, source_kind).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn rename_character(
    new_name: String,
    state: State<'_, AppState>,
) -> Result<ApplyResultPayload, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Game database not loaded.".to_string())?;
        let summary = {
            let guard = state.loaded_character.lock().unwrap();
            let loaded = guard
                .as_ref()
                .ok_or_else(|| "No character is currently loaded.".to_string())?;
            loaded.summary.clone()
        };

        let (backup, final_save_path, new_sha256) = backup_manager(&state.backup_root)
            .rename_character_with_backup(&summary.save_path, &summary.sha256, &new_name)
            .map_err(|e| e.to_string())?;

        let refreshed_summary = inspect_character_file(&final_save_path, summary.source_kind)
            .map_err(|e| e.to_string())?;
        let refreshed_save =
            CharacterSave::from_file(&final_save_path).map_err(|e| e.to_string())?;
        let refreshed_draft = RespecDraft::from_character(&refreshed_save, &db);
        let refreshed_preview = validate_respec(&refreshed_save, &refreshed_draft, &db);
        let backups = backup_manager(&state.backup_root)
            .list_backups(&final_save_path)
            .map_err(|e| e.to_string())?;

        *state.loaded_character.lock().unwrap() = Some(LoadedCharacterInternal {
            summary: refreshed_summary.clone(),
            save: refreshed_save,
        });

        Ok(ApplyResultPayload {
            backup,
            new_sha256,
            loaded: LoadedCharacterPayload {
                summary: refreshed_summary,
                draft: refreshed_draft,
                preview: refreshed_preview,
                backups,
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn update_character_currency_cmd(
    money: u32,
    tributes: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ApplyResultPayload, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Game database not loaded.".to_string())?;
        let summary = {
            let guard = state.loaded_character.lock().unwrap();
            let loaded = guard
                .as_ref()
                .ok_or_else(|| "No character is currently loaded.".to_string())?;
            loaded.summary.clone()
        };

        let mgr = backup_manager(&state.backup_root);
        let (backup, new_sha256) =
            update_character_currency(&summary.save_path, &summary.sha256, money, tributes, &mgr)
                .map_err(|e| e.to_string())?;

        let refreshed_summary = inspect_character_file(&summary.save_path, summary.source_kind)
            .map_err(|e| e.to_string())?;
        let refreshed_save =
            CharacterSave::from_file(&summary.save_path).map_err(|e| e.to_string())?;
        let refreshed_draft = RespecDraft::from_character(&refreshed_save, &db);
        let refreshed_preview = validate_respec(&refreshed_save, &refreshed_draft, &db);
        let backups = mgr
            .list_backups(&summary.save_path)
            .map_err(|e| e.to_string())?;

        *state.loaded_character.lock().unwrap() = Some(LoadedCharacterInternal {
            summary: refreshed_summary.clone(),
            save: refreshed_save,
        });

        Ok(ApplyResultPayload {
            backup,
            new_sha256,
            loaded: LoadedCharacterPayload {
                summary: refreshed_summary,
                draft: refreshed_draft,
                preview: refreshed_preview,
                backups,
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_character_factions_cmd(
    state: State<'_, AppState>,
) -> Result<Vec<FactionStandingView>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = state.loaded_character.lock().unwrap();
        let loaded = guard
            .as_ref()
            .ok_or_else(|| "No character is currently loaded.".to_string())?;
        Ok(get_character_factions(&loaded.save))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn update_character_factions_cmd(
    updates: Vec<FactionStandingUpdate>,
    state: State<'_, AppState>,
) -> Result<ApplyResultPayload, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state
            .db
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Game database not loaded.".to_string())?;
        let summary = {
            let guard = state.loaded_character.lock().unwrap();
            let loaded = guard
                .as_ref()
                .ok_or_else(|| "No character is currently loaded.".to_string())?;
            loaded.summary.clone()
        };

        let mgr = backup_manager(&state.backup_root);
        let (backup, new_sha256) = apply_faction_updates_with_backup(
            &summary.save_path,
            &summary.sha256,
            &updates,
            &mgr,
        )
        .map_err(|e| e.to_string())?;

        let refreshed_summary = inspect_character_file(&summary.save_path, summary.source_kind)
            .map_err(|e| e.to_string())?;
        let refreshed_save =
            CharacterSave::from_file(&summary.save_path).map_err(|e| e.to_string())?;
        let refreshed_draft = RespecDraft::from_character(&refreshed_save, &db);
        let refreshed_preview = validate_respec(&refreshed_save, &refreshed_draft, &db);
        let backups = mgr
            .list_backups(&summary.save_path)
            .map_err(|e| e.to_string())?;

        *state.loaded_character.lock().unwrap() = Some(LoadedCharacterInternal {
            summary: refreshed_summary.clone(),
            save: refreshed_save,
        });

        Ok(ApplyResultPayload {
            backup,
            new_sha256,
            loaded: LoadedCharacterPayload {
                summary: refreshed_summary,
                draft: refreshed_draft,
                preview: refreshed_preview,
                backups,
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn default_expansion_status_for_db(db: &Option<GameDatabase>) -> u8 {
    let Some(db) = db else {
        return 3;
    };
    if db.expansions_detected.iter().any(|e| e.contains("Asterkarn")) {
        7
    } else if db.expansions_detected.iter().any(|e| e.contains("Forgotten")) {
        3
    } else if db.expansions_detected.iter().any(|e| e.contains("Malmouth")) {
        1
    } else {
        0
    }
}

#[tauri::command]
async fn query_blueprints_cmd(
    app: AppHandle,
    save_root: String,
    hardcore: bool,
    query: Option<String>,
    rarity: Option<String>,
    status_filter: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
    state: State<'_, AppState>,
) -> Result<CollectionQueryResult, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || {
        query_blueprints_collection(
            &PathBuf::from(save_root),
            hardcore,
            query.as_deref().unwrap_or(""),
            rarity.as_deref(),
            status_filter.as_deref(),
            limit.unwrap_or(60),
            offset.unwrap_or(0),
            &ref_db,
            game_dir.as_deref(),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_blueprint_unlocked_cmd(
    save_root: String,
    hardcore: bool,
    blueprint_id: String,
    unlocked: bool,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let exp = default_expansion_status_for_db(&state.db.lock().unwrap());
        let mgr = backup_manager(&state.backup_root);
        set_blueprint_unlocked_with_backup(
            &PathBuf::from(save_root),
            hardcore,
            &blueprint_id,
            unlocked,
            exp,
            &mgr,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn unlock_all_blueprints_cmd(
    app: AppHandle,
    save_root: String,
    hardcore: bool,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let exp = default_expansion_status_for_db(&state.db.lock().unwrap());
        let mgr = backup_manager(&state.backup_root);
        unlock_all_blueprints_with_backup(&PathBuf::from(save_root), hardcore, &ref_db, exp, &mgr)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn query_illusions_collection_cmd(
    app: AppHandle,
    save_root: String,
    hardcore: bool,
    slot: Option<String>,
    query: Option<String>,
    rarity: Option<String>,
    status_filter: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
    state: State<'_, AppState>,
) -> Result<CollectionQueryResult, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || {
        query_illusions_collection(
            &PathBuf::from(save_root),
            hardcore,
            slot.as_deref(),
            query.as_deref().unwrap_or(""),
            rarity.as_deref(),
            status_filter.as_deref(),
            limit.unwrap_or(60),
            offset.unwrap_or(0),
            &ref_db,
            game_dir.as_deref(),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_illusion_unlocked_cmd(
    save_root: String,
    hardcore: bool,
    item_id: String,
    slot: String,
    unlocked: bool,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let exp = default_expansion_status_for_db(&state.db.lock().unwrap());
        let mgr = backup_manager(&state.backup_root);
        set_illusion_unlocked_with_backup(
            &PathBuf::from(save_root),
            hardcore,
            &item_id,
            &slot,
            unlocked,
            exp,
            &mgr,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn unlock_all_illusions_cmd(
    app: AppHandle,
    save_root: String,
    hardcore: bool,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let exp = default_expansion_status_for_db(&state.db.lock().unwrap());
        let mgr = backup_manager(&state.backup_root);
        unlock_all_illusions_with_backup(&PathBuf::from(save_root), hardcore, &ref_db, exp, &mgr)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn search_all_inventories_cmd(
    app: AppHandle,
    save_root: String,
    query: Option<String>,
    slot: Option<String>,
    rarity: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<CrossCharSearchResult, String> {
    let ref_db = ensure_ref_db(&app, state.inner()).await?;
    let game_dir = state.game_dir.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || {
        Ok(search_all_inventories(
            &PathBuf::from(save_root),
            query.as_deref().unwrap_or(""),
            slot.as_deref(),
            rarity.as_deref(),
            limit.unwrap_or(150),
            &ref_db,
            game_dir.as_deref(),
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_backups_for_path(
    save_path: String,
    state: State<'_, AppState>,
) -> Result<Vec<BackupEntry>, String> {
    let backup_root = state.backup_root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        backup_manager(&backup_root)
            .list_backups(&PathBuf::from(&save_path))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn restore_backup_for_path(
    save_path: String,
    backup_id: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let backup_root = state.backup_root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = PathBuf::from(&save_path);
        let current_sha = std::fs::read(&path)
            .map(|b| gd_core::discovery::sha256_hex(&b))
            .unwrap_or_default();
        backup_manager(&backup_root)
            .restore_backup(&path, &current_sha, &backup_id)
            .map(|(_, new_sha)| new_sha)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_soundtrack_tracks(state: State<'_, AppState>) -> Result<Vec<MusicTrack>, String> {
    let game_dir = state
        .game_dir
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Select a Grim Dawn install folder first.".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        list_music_tracks(&game_dir).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn load_soundtrack_track(
    arc_rel: String,
    entry_name: String,
    state: State<'_, AppState>,
) -> Result<tauri::ipc::Response, String> {
    let game_dir = state
        .game_dir
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Select a Grim Dawn install folder first.".to_string())?;
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        extract_music_track_bytes(&game_dir, &arc_rel, &entry_name).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
async fn export_soundtrack_track(
    arc_rel: String,
    entry_name: String,
    dest_path: String,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let game_dir = state
        .game_dir
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Select a Grim Dawn install folder first.".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        export_music_track(&game_dir, &arc_rel, &entry_name, &PathBuf::from(&dest_path))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_app_version() -> String {
    updates::current_app_version()
}

#[tauri::command]
async fn check_for_updates() -> Result<updates::ReleaseCheckResult, String> {
    tauri::async_runtime::spawn_blocking(updates::check_latest_release)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_release_url(url: String) -> Result<(), String> {
    updates::open_release_url(&url)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(window_state::record)
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            app.manage(AppState {
                game_dir: Arc::new(Mutex::new(None)),
                db: Arc::new(Mutex::new(None)),
                ref_db: Arc::new(Mutex::new(None)),
                world_map: Arc::new(Mutex::new(None)),
                loaded_character: Arc::new(Mutex::new(None)),
                backup_root: data_dir.join("backups"),
                cache_root: data_dir.join("cache"),
            });
            window_state::restore(app)
        })
        .invoke_handler(tauri::generate_handler![
            get_app_version,
            check_for_updates,
            open_release_url,
            check_game_running,
            bootstrap,
            set_game_dir,
            list_characters,
            load_character,
            preview_respec,
            apply_respec,
            restore_character_backup,
            get_reference_summary,
            query_items,
            query_monsters,
            query_pets,
            get_shrine_checklist,
            get_world_map,
            get_character_build_input,
            encode_build_code,
            decode_build_code,
            preview_speculative_build,
            calculate_build_sheet,
            get_character_equipment,
            get_character_render_scene,
            get_speculative_render_scene,
            query_transmogs,
            apply_transmogs,
            get_character_inventory,
            list_shared_stashes,
            get_shared_stash,
            query_affixes_cmd,
            remove_inventory_item,
            craft_inventory_item,
            transfer_inventory_item,
            clone_character_cmd,
            create_new_character_cmd,
            create_character_from_build_cmd,
            update_character_currency_cmd,
            get_character_factions_cmd,
            update_character_factions_cmd,
            query_blueprints_cmd,
            set_blueprint_unlocked_cmd,
            unlock_all_blueprints_cmd,
            query_illusions_collection_cmd,
            set_illusion_unlocked_cmd,
            unlock_all_illusions_cmd,
            search_all_inventories_cmd,
            list_backups_for_path,
            restore_backup_for_path,
            rename_character,
            list_soundtrack_tracks,
            load_soundtrack_track,
            export_soundtrack_track,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Grim Dawn Toolkit");
}
