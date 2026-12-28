use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::archive::{ITEM_ARC_LAYERS, load_tex_dims_only, load_tex_icons_with_dims};
use crate::backup::BackupManager;
use crate::discovery::sha256_hex;
use crate::error::{GdError, Result};
use crate::gamedata::normalize_record_path;
use crate::reference::{ItemEntry, ReferenceDatabase, StatBlock};
use crate::save::items::{InventoryItem, ItemBase, StashItem};
use crate::save::{CharacterSave, SharedStash};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContainerRef {
    CharacterBag {
        save_path: PathBuf,
        sack_index: usize,
    },
    CharacterStash {
        save_path: PathBuf,
        page_index: usize,
    },
    SharedStash {
        stash_path: PathBuf,
        page_index: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GridItemView {
    pub index: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub item_id: String,
    pub display_name: String,
    pub base_name: String,
    pub prefix_name: Option<String>,
    pub suffix_name: Option<String>,
    pub component_name: Option<String>,
    pub augment_name: Option<String>,
    pub rarity: Option<String>,
    pub slot: Option<String>,
    pub level_req: u32,
    pub armor: u32,
    pub stack_count: u32,
    pub set_name: Option<String>,
    pub icon_data_url: Option<String>,
    pub stats: Option<StatBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InventoryBagView {
    pub sack_index: usize,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub items: Vec<GridItemView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StashPageView {
    pub page_index: usize,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub items: Vec<GridItemView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterInventoryView {
    pub save_path: PathBuf,
    pub sha256: String,
    pub name: String,
    pub hardcore: bool,
    pub bags: Vec<InventoryBagView>,
    pub personal_stash_pages: Vec<StashPageView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedStashCandidate {
    pub stash_path: PathBuf,
    pub label: String,
    pub hardcore: bool,
    pub exists: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedStashView {
    pub stash_path: PathBuf,
    pub label: String,
    pub hardcore: bool,
    pub exists: bool,
    pub sha256: Option<String>,
    pub pages: Vec<StashPageView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftItemRequest {
    pub item_id: String,
    pub prefix_id: Option<String>,
    pub suffix_id: Option<String>,
    pub component_id: Option<String>,
    pub augment_id: Option<String>,
    pub stack_count: u32,
    pub seed: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AffixOption {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryMutationResult {
    pub message: String,
    pub placed_x: Option<u32>,
    pub placed_y: Option<u32>,
}

pub fn discover_shared_stashes(save_root: &Path) -> Vec<SharedStashCandidate> {
    let base_dir = if save_root
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("main"))
    {
        save_root.parent().unwrap_or(save_root)
    } else {
        save_root
    };
    let softcore = base_dir.join("transfer.gst");
    let hardcore = base_dir.join("transfer.gsh");
    vec![
        SharedStashCandidate {
            exists: softcore.is_file(),
            stash_path: softcore,
            label: "Shared Transfer Stash (Softcore)".to_string(),
            hardcore: false,
        },
        SharedStashCandidate {
            exists: hardcore.is_file(),
            stash_path: hardcore,
            label: "Shared Transfer Stash (Hardcore)".to_string(),
            hardcore: true,
        },
    ]
}

pub fn query_affixes(
    ref_db: &ReferenceDatabase,
    kind: Option<&str>,
    query: &str,
    limit: usize,
) -> Vec<AffixOption> {
    let q = query.trim().to_ascii_lowercase();
    let mut out = Vec::new();
    for (id, name) in &ref_db.affix_names {
        let inferred_kind = if id.contains("/prefix/") {
            "prefix"
        } else if id.contains("/suffix/") {
            "suffix"
        } else {
            continue;
        };
        if let Some(wanted) = kind
            && !wanted.is_empty()
            && wanted != inferred_kind
        {
            continue;
        }
        if !q.is_empty()
            && !name.to_ascii_lowercase().contains(&q)
            && !id.to_ascii_lowercase().contains(&q)
        {
            continue;
        }
        out.push(AffixOption {
            id: id.clone(),
            name: name.clone(),
            kind: inferred_kind.to_string(),
        });
        if out.len() >= limit {
            break;
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn build_character_inventory_view(
    save_path: &Path,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> Result<CharacterInventoryView> {
    let raw = std::fs::read(save_path)?;
    let sha256 = sha256_hex(&raw);
    let save = CharacterSave::from_bytes(&raw)?;

    let mut wanted_bitmaps = HashSet::new();
    for sack in &save.inventory.sacks {
        for item in &sack.items {
            collect_item_bitmap(&item.base.item_id, ref_db, &mut wanted_bitmaps);
        }
    }
    for page in &save.stash.pages {
        for item in &page.items {
            collect_item_bitmap(&item.base.item_id, ref_db, &mut wanted_bitmaps);
        }
    }

    let icons = game_dir
        .map(|d| load_tex_icons_with_dims(d, &ITEM_ARC_LAYERS, &wanted_bitmaps))
        .unwrap_or_default();

    let mut bags = Vec::with_capacity(save.inventory.sacks.len());
    for (sack_idx, sack) in save.inventory.sacks.iter().enumerate() {
        let mut width = default_bag_width(sack_idx);
        let mut height = default_bag_height(sack_idx);
        let mut items = Vec::with_capacity(sack.items.len());
        for (idx, inv_item) in sack.items.iter().enumerate() {
            let x = inv_item.x.max(0) as u32;
            let y = inv_item.y.max(0) as u32;
            let view = build_grid_item_view(idx, x, y, &inv_item.base, ref_db, &icons);
            width = width.max(view.x + view.width);
            height = height.max(view.y + view.height);
            items.push(view);
        }
        let label = if sack_idx == 0 {
            "Main Backpack".to_string()
        } else {
            format!("Bag {sack_idx}")
        };
        bags.push(InventoryBagView {
            sack_index: sack_idx,
            label,
            width,
            height,
            items,
        });
    }

    let mut personal_stash_pages = Vec::with_capacity(save.stash.pages.len());
    for (page_idx, page) in save.stash.pages.iter().enumerate() {
        personal_stash_pages.push(build_stash_page_view(page_idx, page, ref_db, &icons));
    }

    Ok(CharacterInventoryView {
        save_path: save_path.to_path_buf(),
        sha256,
        name: save.header.name,
        hardcore: save.header.hardcore != 0,
        bags,
        personal_stash_pages,
    })
}

pub fn build_shared_stash_view(
    stash_path: &Path,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> Result<SharedStashView> {
    let hardcore = is_hardcore_stash_path(stash_path);
    let label = if hardcore {
        "Shared Transfer Stash (Hardcore)".to_string()
    } else {
        "Shared Transfer Stash (Softcore)".to_string()
    };

    if !stash_path.is_file() {
        return Ok(SharedStashView {
            stash_path: stash_path.to_path_buf(),
            label,
            hardcore,
            exists: false,
            sha256: None,
            pages: vec![StashPageView {
                page_index: 0,
                label: "Tab 1".to_string(),
                width: 10,
                height: 18,
                items: Vec::new(),
            }],
        });
    }

    let raw = std::fs::read(stash_path)?;
    let sha256 = sha256_hex(&raw);
    let stash = SharedStash::from_bytes(&raw)?;

    let mut wanted_bitmaps = HashSet::new();
    for page in &stash.sacks {
        for item in &page.items {
            collect_item_bitmap(&item.base.item_id, ref_db, &mut wanted_bitmaps);
        }
    }
    let icons = game_dir
        .map(|d| load_tex_icons_with_dims(d, &ITEM_ARC_LAYERS, &wanted_bitmaps))
        .unwrap_or_default();

    let pages = stash
        .sacks
        .iter()
        .enumerate()
        .map(|(idx, p)| build_stash_page_view(idx, p, ref_db, &icons))
        .collect();

    Ok(SharedStashView {
        stash_path: stash_path.to_path_buf(),
        label,
        hardcore,
        exists: true,
        sha256: Some(sha256),
        pages,
    })
}

pub fn remove_item_from_container(
    container: &ContainerRef,
    item_index: usize,
    backup_manager: &BackupManager,
) -> Result<InventoryMutationResult> {
    backup_manager.ensure_game_not_running()?;
    match container {
        ContainerRef::CharacterBag {
            save_path,
            sack_index,
        } => {
            let (mut save, sha) = read_save_with_sha(save_path)?;
            let sack = save
                .inventory
                .sacks
                .get_mut(*sack_index)
                .ok_or_else(|| GdError::ValidationFailed(format!("Bag {sack_index} does not exist.")))?;
            if item_index >= sack.items.len() {
                return Err(GdError::ValidationFailed("Item index out of range.".to_string()));
            }
            let removed = sack.items.remove(item_index);
            backup_manager.apply_save_with_backup(
                save_path,
                &sha,
                &save,
                &format!("Remove item ({})", short_item_label(&removed.base.item_id)),
            )?;
            Ok(InventoryMutationResult {
                message: format!("Removed {} from bag.", short_item_label(&removed.base.item_id)),
                placed_x: None,
                placed_y: None,
            })
        }
        ContainerRef::CharacterStash {
            save_path,
            page_index,
        } => {
            let (mut save, sha) = read_save_with_sha(save_path)?;
            let page = save
                .stash
                .pages
                .get_mut(*page_index)
                .ok_or_else(|| {
                    GdError::ValidationFailed(format!("Personal stash tab {page_index} does not exist."))
                })?;
            if item_index >= page.items.len() {
                return Err(GdError::ValidationFailed("Item index out of range.".to_string()));
            }
            let removed = page.items.remove(item_index);
            backup_manager.apply_save_with_backup(
                save_path,
                &sha,
                &save,
                &format!("Remove stash item ({})", short_item_label(&removed.base.item_id)),
            )?;
            Ok(InventoryMutationResult {
                message: format!(
                    "Removed {} from personal stash.",
                    short_item_label(&removed.base.item_id)
                ),
                placed_x: None,
                placed_y: None,
            })
        }
        ContainerRef::SharedStash {
            stash_path,
            page_index,
        } => {
            let (mut stash, sha) = read_shared_stash_with_sha(stash_path)?;
            let page = stash
                .sacks
                .get_mut(*page_index)
                .ok_or_else(|| {
                    GdError::ValidationFailed(format!("Shared stash tab {page_index} does not exist."))
                })?;
            if item_index >= page.items.len() {
                return Err(GdError::ValidationFailed("Item index out of range.".to_string()));
            }
            let removed = page.items.remove(item_index);
            let label = shared_stash_label(stash_path);
            backup_manager.apply_shared_stash_with_backup(
                stash_path,
                sha.as_deref(),
                &stash,
                &label,
                &format!("Remove shared stash item ({})", short_item_label(&removed.base.item_id)),
            )?;
            Ok(InventoryMutationResult {
                message: format!(
                    "Removed {} from {}.",
                    short_item_label(&removed.base.item_id),
                    label
                ),
                placed_x: None,
                placed_y: None,
            })
        }
    }
}

pub fn craft_item_into_container(
    dest: &ContainerRef,
    req: &CraftItemRequest,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
    backup_manager: &BackupManager,
) -> Result<InventoryMutationResult> {
    backup_manager.ensure_game_not_running()?;
    let norm_id = normalize_record_path(&req.item_id);
    if norm_id.is_empty() {
        return Err(GdError::ValidationFailed("Item ID cannot be empty.".to_string()));
    }
    let item_entry = ref_db.find_item(&norm_id).ok_or_else(|| {
        GdError::ValidationFailed(format!("Item '{norm_id}' not found in local Item DB."))
    })?;

    let seed = req.seed.filter(|&s| s != 0).unwrap_or_else(generate_item_seed);
    let stack_count = req.stack_count.clamp(1, 1000);
    let new_item = ItemBase {
        item_id: norm_id.clone(),
        prefix_id: req
            .prefix_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(normalize_record_path)
            .unwrap_or_default(),
        suffix_id: req
            .suffix_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(normalize_record_path)
            .unwrap_or_default(),
        modifier_id: String::new(),
        transmute_id: String::new(),
        seed,
        relic_id: req
            .component_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(normalize_record_path)
            .unwrap_or_default(),
        relic_bonus_id: String::new(),
        relic_seed: if req.component_id.as_deref().is_some_and(|s| !s.trim().is_empty()) {
            seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) | 1
        } else {
            0
        },
        enchantment_id: req
            .augment_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(normalize_record_path)
            .unwrap_or_default(),
        enchantment_level: 0,
        enchantment_seed: if req.augment_id.as_deref().is_some_and(|s| !s.trim().is_empty()) {
            seed.wrapping_mul(2_269_547_7).wrapping_add(1) | 1
        } else {
            0
        },
        ascendant_id: String::new(),
        ascendant_2h_id: String::new(),
        var1: if req.component_id.as_deref().is_some_and(|s| !s.trim().is_empty()) {
            1
        } else {
            0
        },
        stack_count,
        rerolls_used: 0,
        affix_rerolls_used: 0,
    };

    let (x, y) = place_item_into_container(
        dest,
        new_item,
        ref_db,
        game_dir,
        backup_manager,
        &format!("Craft item ({})", item_entry.name),
    )?;

    Ok(InventoryMutationResult {
        message: format!("Crafted {} at ({x}, {y}).", item_entry.name),
        placed_x: Some(x),
        placed_y: Some(y),
    })
}

pub fn transfer_item_between_containers(
    source: &ContainerRef,
    item_index: usize,
    dest: &ContainerRef,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
    backup_manager: &BackupManager,
) -> Result<InventoryMutationResult> {
    backup_manager.ensure_game_not_running()?;
    if source == dest {
        return Err(GdError::ValidationFailed(
            "Source and destination container are the same.".to_string(),
        ));
    }

    if same_backing_file(source, dest) {
        return transfer_within_same_file(source, item_index, dest, ref_db, game_dir, backup_manager);
    }

    let item = peek_item_from_container(source, item_index)?;
    let label = resolve_display_name(&item, ref_db);

    // Write destination first so a full or externally-modified destination never loses the item.
    let (x, y) = place_item_into_container(
        dest,
        item.clone(),
        ref_db,
        game_dir,
        backup_manager,
        &format!("Transfer in ({label})"),
    )?;

    remove_item_from_container(source, item_index, backup_manager)?;

    Ok(InventoryMutationResult {
        message: format!("Transferred {label} to ({x}, {y})."),
        placed_x: Some(x),
        placed_y: Some(y),
    })
}

fn transfer_within_same_file(
    source: &ContainerRef,
    item_index: usize,
    dest: &ContainerRef,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
    backup_manager: &BackupManager,
) -> Result<InventoryMutationResult> {
    match (source, dest) {
        (
            ContainerRef::CharacterBag { save_path, sack_index: src_sack },
            ContainerRef::CharacterBag { sack_index: dst_sack, .. },
        ) => {
            let (mut save, sha) = read_save_with_sha(save_path)?;
            let item = save
                .inventory
                .sacks
                .get(*src_sack)
                .and_then(|s| s.items.get(item_index))
                .ok_or_else(|| GdError::ValidationFailed("Source item not found.".to_string()))?
                .base
                .clone();
            let dst = save
                .inventory
                .sacks
                .get(*dst_sack)
                .ok_or_else(|| GdError::ValidationFailed("Destination bag not found.".to_string()))?;
            let (x, y) = find_free_slot_in_bag(*dst_sack, &dst.items, &item, ref_db, game_dir)?;
            save.inventory.sacks[*src_sack].items.remove(item_index);
            save.inventory.sacks[*dst_sack].items.push(InventoryItem {
                base: item.clone(),
                x: x as i32,
                y: y as i32,
            });
            let label = resolve_display_name(&item, ref_db);
            backup_manager.apply_save_with_backup(
                save_path,
                &sha,
                &save,
                &format!("Move item ({label})"),
            )?;
            Ok(InventoryMutationResult {
                message: format!("Moved {label} to Bag {dst_sack} ({x}, {y})."),
                placed_x: Some(x),
                placed_y: Some(y),
            })
        }
        (
            ContainerRef::CharacterBag { save_path, sack_index },
            ContainerRef::CharacterStash { page_index, .. },
        ) => {
            let (mut save, sha) = read_save_with_sha(save_path)?;
            let item = save
                .inventory
                .sacks
                .get(*sack_index)
                .and_then(|s| s.items.get(item_index))
                .ok_or_else(|| GdError::ValidationFailed("Source item not found.".to_string()))?
                .base
                .clone();
            let page = save
                .stash
                .pages
                .get(*page_index)
                .ok_or_else(|| {
                    GdError::ValidationFailed("Destination personal stash tab not found.".to_string())
                })?;
            let (x, y) = find_free_slot_in_stash(page.width, page.height, &page.items, &item, ref_db, game_dir)?;
            save.inventory.sacks[*sack_index].items.remove(item_index);
            save.stash.pages[*page_index].items.push(StashItem {
                base: item.clone(),
                x: x as f32,
                y: y as f32,
            });
            let label = resolve_display_name(&item, ref_db);
            backup_manager.apply_save_with_backup(
                save_path,
                &sha,
                &save,
                &format!("Move item to personal stash ({label})"),
            )?;
            Ok(InventoryMutationResult {
                message: format!("Moved {label} to Personal Stash Tab {} ({x}, {y}).", page_index + 1),
                placed_x: Some(x),
                placed_y: Some(y),
            })
        }
        (
            ContainerRef::CharacterStash { save_path, page_index },
            ContainerRef::CharacterBag { sack_index, .. },
        ) => {
            let (mut save, sha) = read_save_with_sha(save_path)?;
            let item = save
                .stash
                .pages
                .get(*page_index)
                .and_then(|p| p.items.get(item_index))
                .ok_or_else(|| GdError::ValidationFailed("Source item not found.".to_string()))?
                .base
                .clone();
            let dst = save
                .inventory
                .sacks
                .get(*sack_index)
                .ok_or_else(|| GdError::ValidationFailed("Destination bag not found.".to_string()))?;
            let (x, y) = find_free_slot_in_bag(*sack_index, &dst.items, &item, ref_db, game_dir)?;
            save.stash.pages[*page_index].items.remove(item_index);
            save.inventory.sacks[*sack_index].items.push(InventoryItem {
                base: item.clone(),
                x: x as i32,
                y: y as i32,
            });
            let label = resolve_display_name(&item, ref_db);
            backup_manager.apply_save_with_backup(
                save_path,
                &sha,
                &save,
                &format!("Move item to bag ({label})"),
            )?;
            Ok(InventoryMutationResult {
                message: format!("Moved {label} to bag ({x}, {y})."),
                placed_x: Some(x),
                placed_y: Some(y),
            })
        }
        (
            ContainerRef::CharacterStash { save_path, page_index: src_page },
            ContainerRef::CharacterStash { page_index: dst_page, .. },
        ) => {
            let (mut save, sha) = read_save_with_sha(save_path)?;
            let item = save
                .stash
                .pages
                .get(*src_page)
                .and_then(|p| p.items.get(item_index))
                .ok_or_else(|| GdError::ValidationFailed("Source item not found.".to_string()))?
                .base
                .clone();
            let page = save
                .stash
                .pages
                .get(*dst_page)
                .ok_or_else(|| {
                    GdError::ValidationFailed("Destination personal stash tab not found.".to_string())
                })?;
            let (x, y) = find_free_slot_in_stash(page.width, page.height, &page.items, &item, ref_db, game_dir)?;
            save.stash.pages[*src_page].items.remove(item_index);
            save.stash.pages[*dst_page].items.push(StashItem {
                base: item.clone(),
                x: x as f32,
                y: y as f32,
            });
            let label = resolve_display_name(&item, ref_db);
            backup_manager.apply_save_with_backup(
                save_path,
                &sha,
                &save,
                &format!("Move stash item ({label})"),
            )?;
            Ok(InventoryMutationResult {
                message: format!("Moved {label} to Personal Stash Tab {} ({x}, {y}).", dst_page + 1),
                placed_x: Some(x),
                placed_y: Some(y),
            })
        }
        (
            ContainerRef::SharedStash { stash_path, page_index: src_page },
            ContainerRef::SharedStash { page_index: dst_page, .. },
        ) => {
            let (mut stash, sha) = read_shared_stash_with_sha(stash_path)?;
            let item = stash
                .sacks
                .get(*src_page)
                .and_then(|p| p.items.get(item_index))
                .ok_or_else(|| GdError::ValidationFailed("Source item not found.".to_string()))?
                .base
                .clone();
            let page = stash
                .sacks
                .get(*dst_page)
                .ok_or_else(|| {
                    GdError::ValidationFailed("Destination shared stash tab not found.".to_string())
                })?;
            let (x, y) = find_free_slot_in_stash(page.width, page.height, &page.items, &item, ref_db, game_dir)?;
            stash.sacks[*src_page].items.remove(item_index);
            stash.sacks[*dst_page].items.push(StashItem {
                base: item.clone(),
                x: x as f32,
                y: y as f32,
            });
            let label = resolve_display_name(&item, ref_db);
            let stash_label = shared_stash_label(stash_path);
            backup_manager.apply_shared_stash_with_backup(
                stash_path,
                sha.as_deref(),
                &stash,
                &stash_label,
                &format!("Move shared stash item ({label})"),
            )?;
            Ok(InventoryMutationResult {
                message: format!("Moved {label} to Tab {} ({x}, {y}).", dst_page + 1),
                placed_x: Some(x),
                placed_y: Some(y),
            })
        }
        _ => Err(GdError::ValidationFailed(
            "Unsupported same-file container transfer.".to_string(),
        )),
    }
}

fn place_item_into_container(
    dest: &ContainerRef,
    item: ItemBase,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
    backup_manager: &BackupManager,
    reason: &str,
) -> Result<(u32, u32)> {
    match dest {
        ContainerRef::CharacterBag {
            save_path,
            sack_index,
        } => {
            let (mut save, sha) = read_save_with_sha(save_path)?;
            let sack = save
                .inventory
                .sacks
                .get(*sack_index)
                .ok_or_else(|| GdError::ValidationFailed(format!("Bag {sack_index} does not exist.")))?;
            let (x, y) = find_free_slot_in_bag(*sack_index, &sack.items, &item, ref_db, game_dir)?;
            save.inventory.sacks[*sack_index].items.push(InventoryItem {
                base: item,
                x: x as i32,
                y: y as i32,
            });
            backup_manager.apply_save_with_backup(save_path, &sha, &save, reason)?;
            Ok((x, y))
        }
        ContainerRef::CharacterStash {
            save_path,
            page_index,
        } => {
            let (mut save, sha) = read_save_with_sha(save_path)?;
            let page = save
                .stash
                .pages
                .get(*page_index)
                .ok_or_else(|| {
                    GdError::ValidationFailed(format!("Personal stash tab {page_index} does not exist."))
                })?;
            let (x, y) =
                find_free_slot_in_stash(page.width, page.height, &page.items, &item, ref_db, game_dir)?;
            save.stash.pages[*page_index].items.push(StashItem {
                base: item,
                x: x as f32,
                y: y as f32,
            });
            backup_manager.apply_save_with_backup(save_path, &sha, &save, reason)?;
            Ok((x, y))
        }
        ContainerRef::SharedStash {
            stash_path,
            page_index,
        } => {
            let (mut stash, sha) = if stash_path.is_file() {
                read_shared_stash_with_sha(stash_path)?
            } else {
                // Match sibling softcore/hardcore stash version when bootstrapping a new shared stash file.
                let (ver, exp) = infer_sibling_stash_format(stash_path);
                (SharedStash::new_empty(ver, exp), None)
            };
            let page = stash
                .sacks
                .get(*page_index)
                .ok_or_else(|| {
                    GdError::ValidationFailed(format!("Shared stash tab {page_index} does not exist."))
                })?;
            let (x, y) =
                find_free_slot_in_stash(page.width, page.height, &page.items, &item, ref_db, game_dir)?;
            stash.sacks[*page_index].items.push(StashItem {
                base: item,
                x: x as f32,
                y: y as f32,
            });
            let label = shared_stash_label(stash_path);
            backup_manager.apply_shared_stash_with_backup(
                stash_path,
                sha.as_deref(),
                &stash,
                &label,
                reason,
            )?;
            Ok((x, y))
        }
    }
}

fn peek_item_from_container(source: &ContainerRef, item_index: usize) -> Result<ItemBase> {
    match source {
        ContainerRef::CharacterBag {
            save_path,
            sack_index,
        } => {
            let save = CharacterSave::from_file(save_path)?;
            save.inventory
                .sacks
                .get(*sack_index)
                .and_then(|s| s.items.get(item_index))
                .map(|i| i.base.clone())
                .ok_or_else(|| GdError::ValidationFailed("Source item not found.".to_string()))
        }
        ContainerRef::CharacterStash {
            save_path,
            page_index,
        } => {
            let save = CharacterSave::from_file(save_path)?;
            save.stash
                .pages
                .get(*page_index)
                .and_then(|p| p.items.get(item_index))
                .map(|i| i.base.clone())
                .ok_or_else(|| GdError::ValidationFailed("Source item not found.".to_string()))
        }
        ContainerRef::SharedStash {
            stash_path,
            page_index,
        } => {
            let stash = SharedStash::from_file(stash_path)?;
            stash
                .sacks
                .get(*page_index)
                .and_then(|p| p.items.get(item_index))
                .map(|i| i.base.clone())
                .ok_or_else(|| GdError::ValidationFailed("Source item not found.".to_string()))
        }
    }
}

fn same_backing_file(a: &ContainerRef, b: &ContainerRef) -> bool {
    let pa = match a {
        ContainerRef::CharacterBag { save_path, .. }
        | ContainerRef::CharacterStash { save_path, .. } => save_path,
        ContainerRef::SharedStash { stash_path, .. } => stash_path,
    };
    let pb = match b {
        ContainerRef::CharacterBag { save_path, .. }
        | ContainerRef::CharacterStash { save_path, .. } => save_path,
        ContainerRef::SharedStash { stash_path, .. } => stash_path,
    };
    pa.to_string_lossy()
        .eq_ignore_ascii_case(&pb.to_string_lossy())
}

fn read_save_with_sha(path: &Path) -> Result<(CharacterSave, String)> {
    let raw = std::fs::read(path)?;
    let sha = sha256_hex(&raw);
    let save = CharacterSave::from_bytes(&raw)?;
    Ok((save, sha))
}

fn read_shared_stash_with_sha(path: &Path) -> Result<(SharedStash, Option<String>)> {
    let raw = std::fs::read(path)?;
    let sha = sha256_hex(&raw);
    let stash = SharedStash::from_bytes(&raw)?;
    Ok((stash, Some(sha)))
}

fn infer_sibling_stash_format(stash_path: &Path) -> (u32, u8) {
    if let Some(parent) = stash_path.parent() {
        for sibling in ["transfer.gst", "transfer.gsh"] {
            let p = parent.join(sibling);
            if p.is_file()
                && let Ok(existing) = SharedStash::from_file(&p)
            {
                return (existing.version, existing.expansion_status);
            }
        }
    }
    (11, 7)
}

fn find_free_slot_in_bag(
    sack_index: usize,
    existing: &[InventoryItem],
    incoming: &ItemBase,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> Result<(u32, u32)> {
    let width = default_bag_width(sack_index);
    let height = default_bag_height(sack_index);
    let coords: Vec<(u32, u32, &str)> = existing
        .iter()
        .map(|i| (i.x.max(0) as u32, i.y.max(0) as u32, i.base.item_id.as_str()))
        .collect();
    find_free_slot(width, height, &coords, &incoming.item_id, ref_db, game_dir)
}

fn find_free_slot_in_stash(
    width: u32,
    height: u32,
    existing: &[StashItem],
    incoming: &ItemBase,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> Result<(u32, u32)> {
    let coords: Vec<(u32, u32, &str)> = existing
        .iter()
        .map(|i| (i.x.round().max(0.0) as u32, i.y.round().max(0.0) as u32, i.base.item_id.as_str()))
        .collect();
    find_free_slot(width.max(8), height.max(8), &coords, &incoming.item_id, ref_db, game_dir)
}

fn find_free_slot(
    grid_w: u32,
    grid_h: u32,
    existing: &[(u32, u32, &str)],
    incoming_item_id: &str,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> Result<(u32, u32)> {
    let mut wanted = HashSet::new();
    for (_, _, id) in existing {
        collect_item_bitmap(id, ref_db, &mut wanted);
    }
    collect_item_bitmap(incoming_item_id, ref_db, &mut wanted);
    let dims = game_dir
        .map(|d| load_tex_dims_only(d, &ITEM_ARC_LAYERS, &wanted))
        .unwrap_or_default();

    let mut occupied = vec![vec![false; grid_w as usize]; grid_h as usize];
    for &(ix, iy, id) in existing {
        let (iw, ih) = item_cell_size(id, ref_db, &dims);
        for dy in 0..ih {
            for dx in 0..iw {
                let gx = (ix + dx) as usize;
                let gy = (iy + dy) as usize;
                if gy < grid_h as usize && gx < grid_w as usize {
                    occupied[gy][gx] = true;
                }
            }
        }
    }

    let (need_w, need_h) = item_cell_size(incoming_item_id, ref_db, &dims);
    if need_w > grid_w || need_h > grid_h {
        return Err(GdError::ValidationFailed(
            "Item is larger than the destination grid.".to_string(),
        ));
    }

    for x in 0..=(grid_w - need_w) {
        for y in 0..=(grid_h - need_h) {
            let mut fits = true;
            'check: for dy in 0..need_h {
                for dx in 0..need_w {
                    if occupied[(y + dy) as usize][(x + dx) as usize] {
                        fits = false;
                        break 'check;
                    }
                }
            }
            if fits {
                return Ok((x, y));
            }
        }
    }

    Err(GdError::ValidationFailed(
        "No free space in destination bag or stash tab for this item.".to_string(),
    ))
}

fn build_stash_page_view(
    page_idx: usize,
    page: &crate::save::items::StashPage,
    ref_db: &ReferenceDatabase,
    icons: &HashMap<String, (u32, u32, String)>,
) -> StashPageView {
    let mut width = page.width.max(8);
    let mut height = page.height.max(8);
    let mut items = Vec::with_capacity(page.items.len());
    for (idx, st_item) in page.items.iter().enumerate() {
        let x = st_item.x.round().max(0.0) as u32;
        let y = st_item.y.round().max(0.0) as u32;
        let view = build_grid_item_view(idx, x, y, &st_item.base, ref_db, icons);
        width = width.max(view.x + view.width);
        height = height.max(view.y + view.height);
        items.push(view);
    }
    let label = if !page.button_name.trim().is_empty() {
        page.button_name.clone()
    } else {
        format!("Tab {}", page_idx + 1)
    };
    StashPageView {
        page_index: page_idx,
        label,
        width,
        height,
        items,
    }
}

fn build_grid_item_view(
    index: usize,
    x: u32,
    y: u32,
    base: &ItemBase,
    ref_db: &ReferenceDatabase,
    icons: &HashMap<String, (u32, u32, String)>,
) -> GridItemView {
    let norm_id = normalize_record_path(&base.item_id);
    let entry = ref_db.find_item(&norm_id);
    let base_name = entry
        .map(|e| e.name.clone())
        .unwrap_or_else(|| short_item_label(&norm_id));
    let prefix_name = (!base.prefix_id.is_empty())
        .then(|| normalize_record_path(&base.prefix_id))
        .and_then(|id| ref_db.affix_names.get(&id).cloned());
    let suffix_name = (!base.suffix_id.is_empty())
        .then(|| normalize_record_path(&base.suffix_id))
        .and_then(|id| ref_db.affix_names.get(&id).cloned());
    let component_name = (!base.relic_id.is_empty())
        .then(|| ref_db.find_item(&base.relic_id).map(|e| e.name.clone()))
        .flatten();
    let augment_name = (!base.enchantment_id.is_empty())
        .then(|| ref_db.find_item(&base.enchantment_id).map(|e| e.name.clone()))
        .flatten();

    let mut parts = Vec::new();
    if let Some(ref p) = prefix_name {
        parts.push(p.as_str());
    }
    parts.push(base_name.as_str());
    if let Some(ref s) = suffix_name {
        parts.push(s.as_str());
    }
    let display_name = parts.join(" ");

    let tex_info = entry
        .and_then(|e| e.bitmap_path.as_ref())
        .and_then(|bmp| icons.get(bmp));
    let (width, height) = if let Some((px_w, px_h, _)) = tex_info {
        px_to_cells(*px_w, *px_h)
    } else {
        fallback_slot_size(entry)
    };
    let icon_data_url = tex_info.map(|(_, _, u)| u.clone());

    GridItemView {
        index,
        x,
        y,
        width,
        height,
        item_id: norm_id,
        display_name,
        base_name,
        prefix_name,
        suffix_name,
        component_name,
        augment_name,
        rarity: entry.map(|e| e.rarity.clone()),
        slot: entry.map(|e| e.slot.clone()),
        level_req: entry.map(|e| e.level_req).unwrap_or(0),
        armor: entry.map(|e| e.stats.armor).unwrap_or(0),
        stack_count: base.stack_count.max(1),
        set_name: entry.and_then(|e| e.set_name.clone()),
        icon_data_url,
        stats: entry.map(|e| e.stats.clone()),
    }
}

fn resolve_display_name(base: &ItemBase, ref_db: &ReferenceDatabase) -> String {
    let norm_id = normalize_record_path(&base.item_id);
    ref_db
        .find_item(&norm_id)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| short_item_label(&norm_id))
}

fn collect_item_bitmap(
    item_id: &str,
    ref_db: &ReferenceDatabase,
    out: &mut HashSet<String>,
) {
    if !item_id.is_empty()
        && let Some(entry) = ref_db.find_item(item_id)
        && let Some(ref bmp) = entry.bitmap_path
    {
        out.insert(bmp.clone());
    }
}

fn item_cell_size(
    item_id: &str,
    ref_db: &ReferenceDatabase,
    dims: &HashMap<String, (u32, u32)>,
) -> (u32, u32) {
    let entry = ref_db.find_item(item_id);
    if let Some(bmp) = entry.and_then(|e| e.bitmap_path.as_ref())
        && let Some(&(px_w, px_h)) = dims.get(bmp)
    {
        return px_to_cells(px_w, px_h);
    }
    fallback_slot_size(entry)
}

fn px_to_cells(px_w: u32, px_h: u32) -> (u32, u32) {
    let w = px_w.div_ceil(32).clamp(1, 4);
    let h = px_h.div_ceil(32).clamp(1, 4);
    (w, h)
}

fn fallback_slot_size(entry: Option<&ItemEntry>) -> (u32, u32) {
    match entry.map(|e| e.slot.as_str()).unwrap_or("") {
        "Chest" | "Legs" | "Off-Hand" => (2, 3),
        "Head" | "Hands" | "Feet" | "Shoulders" => (2, 2),
        "Waist" => (2, 1),
        "Weapon 1H" => (1, 3),
        "Weapon 2H" | "Shield" => (2, 4),
        _ => (1, 1),
    }
}

fn default_bag_width(sack_index: usize) -> u32 {
    if sack_index == 0 { 12 } else { 8 }
}

fn default_bag_height(_sack_index: usize) -> u32 {
    8
}

fn is_hardcore_stash_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gsh") || e.eq_ignore_ascii_case("dsh"))
}

fn shared_stash_label(path: &Path) -> String {
    if is_hardcore_stash_path(path) {
        "Shared Transfer Stash (Hardcore)".to_string()
    } else {
        "Shared Transfer Stash (Softcore)".to_string()
    }
}

fn short_item_label(item_id: &str) -> String {
    item_id
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(item_id)
        .trim_end_matches(".dbr")
        .to_string()
}

fn generate_item_seed() -> u32 {
    let nanos = OffsetDateTime::now_utc().unix_timestamp_nanos() as u64;
    let mixed = (nanos ^ (nanos >> 21) ^ (nanos.wrapping_mul(0x9e37_79b9_7f4a_7c15))) as u32;
    mixed | 1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrossCharItemHit {
    pub owner_name: String,
    pub hardcore: bool,
    pub source_kind: String,
    pub location_label: String,
    pub file_path: String,
    pub container_index: usize,
    pub item_id: String,
    pub display_name: String,
    pub prefix_name: Option<String>,
    pub suffix_name: Option<String>,
    pub component_name: Option<String>,
    pub augment_name: Option<String>,
    pub slot: String,
    pub rarity: String,
    pub level_req: u32,
    pub stack_count: u32,
    pub icon_data_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrossCharSearchResult {
    pub total_matches: usize,
    pub characters_scanned: usize,
    pub shared_stashes_scanned: usize,
    #[serde(default)]
    pub skipped_files: Vec<String>,
    pub hits: Vec<CrossCharItemHit>,
}

pub fn search_all_inventories(
    save_root: &Path,
    query: &str,
    slot_filter: Option<&str>,
    rarity_filter: Option<&str>,
    limit: usize,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> CrossCharSearchResult {
    let q = query.trim().to_ascii_lowercase();
    let mut characters_scanned = 0usize;
    let mut shared_stashes_scanned = 0usize;
    let mut skipped_files: Vec<String> = Vec::new();

    struct RawHit {
        owner_name: String,
        hardcore: bool,
        source_kind: String,
        location_label: String,
        file_path: String,
        container_index: usize,
        base: ItemBase,
    }

    let mut matched_raw: Vec<RawHit> = Vec::new();
    let mut check_item = |owner_name: &str,
                          hardcore: bool,
                          source_kind: &str,
                          location_label: String,
                          file_path: &str,
                          container_index: usize,
                          base: &ItemBase| {
        if base.item_id.is_empty() {
            return;
        }
        let norm_id = normalize_record_path(&base.item_id);
        let entry = ref_db.find_item(&norm_id);
        let slot = entry.map(|e| e.slot.as_str()).unwrap_or("Other");
        let rarity = entry.map(|e| e.rarity.as_str()).unwrap_or("Common");

        if let Some(sf) = slot_filter
            && !sf.is_empty()
            && !slot.eq_ignore_ascii_case(sf)
        {
            return;
        }
        if let Some(rf) = rarity_filter
            && !rf.is_empty()
            && !rarity.eq_ignore_ascii_case(rf)
        {
            return;
        }

        if !q.is_empty() {
            let base_name = entry.map(|e| e.name.as_str()).unwrap_or("");
            let prefix_name = if base.prefix_id.is_empty() {
                ""
            } else {
                ref_db
                    .affix_names
                    .get(&normalize_record_path(&base.prefix_id))
                    .map(String::as_str)
                    .unwrap_or("")
            };
            let suffix_name = if base.suffix_id.is_empty() {
                ""
            } else {
                ref_db
                    .affix_names
                    .get(&normalize_record_path(&base.suffix_id))
                    .map(String::as_str)
                    .unwrap_or("")
            };
            let comp_name = if base.relic_id.is_empty() {
                ""
            } else {
                ref_db
                    .find_item(&base.relic_id)
                    .map(|e| e.name.as_str())
                    .unwrap_or("")
            };
            let aug_name = if base.enchantment_id.is_empty() {
                ""
            } else {
                ref_db
                    .find_item(&base.enchantment_id)
                    .map(|e| e.name.as_str())
                    .unwrap_or("")
            };
            let matches_text = base_name.to_ascii_lowercase().contains(&q)
                || norm_id.contains(&q)
                || prefix_name.to_ascii_lowercase().contains(&q)
                || suffix_name.to_ascii_lowercase().contains(&q)
                || comp_name.to_ascii_lowercase().contains(&q)
                || aug_name.to_ascii_lowercase().contains(&q)
                || owner_name.to_ascii_lowercase().contains(&q);
            if !matches_text {
                return;
            }
        }

        matched_raw.push(RawHit {
            owner_name: owner_name.to_string(),
            hardcore,
            source_kind: source_kind.to_string(),
            location_label,
            file_path: file_path.to_string(),
            container_index,
            base: base.clone(),
        });
    };

    const EQUIP_LABELS: &[&str] = &[
        "Head", "Amulet", "Chest", "Legs", "Feet", "Hands", "Ring 1", "Ring 2", "Belt",
        "Shoulders", "Medal", "Relic",
    ];

    if let Ok(entries) = std::fs::read_dir(save_root) {
        for entry in entries.flatten() {
            let gdc = entry.path().join("player.gdc");
            if !gdc.is_file() {
                continue;
            }
            let save = match CharacterSave::from_file(&gdc) {
                Ok(s) => s,
                Err(err) => {
                    let folder = entry.file_name().to_string_lossy().into_owned();
                    skipped_files.push(format!("{folder}/player.gdc ({err})"));
                    continue;
                }
            };
            characters_scanned += 1;
            let owner = save.header.name.clone();
            let hc = save.header.hardcore != 0;
            let path_str = gdc.to_string_lossy().to_string();

            if let Some(ref eq) = save.inventory.equipment {
                for (idx, item) in eq.equipment.iter().enumerate() {
                    let lbl = EQUIP_LABELS.get(idx).copied().unwrap_or("Equipped");
                    check_item(
                        &owner,
                        hc,
                        "equipped",
                        format!("Equipped: {lbl}"),
                        &path_str,
                        idx,
                        &item.base,
                    );
                }
                for (idx, item) in eq.weapon1.iter().enumerate() {
                    let lbl = if idx == 0 {
                        "Equipped: Weapon Set I (Main)"
                    } else {
                        "Equipped: Weapon Set I (Off)"
                    };
                    check_item(&owner, hc, "equipped", lbl.to_string(), &path_str, idx, &item.base);
                }
                for (idx, item) in eq.weapon2.iter().enumerate() {
                    let lbl = if idx == 0 {
                        "Equipped: Weapon Set II (Main)"
                    } else {
                        "Equipped: Weapon Set II (Off)"
                    };
                    check_item(&owner, hc, "equipped", lbl.to_string(), &path_str, idx, &item.base);
                }
            }

            for (s_idx, sack) in save.inventory.sacks.iter().enumerate() {
                let lbl = if s_idx == 0 {
                    "Main Backpack".to_string()
                } else {
                    format!("Extra Bag {s_idx}")
                };
                for item in &sack.items {
                    check_item(&owner, hc, "bag", lbl.clone(), &path_str, s_idx, &item.base);
                }
            }

            for (p_idx, page) in save.stash.pages.iter().enumerate() {
                let lbl = format!("Personal Stash Tab {}", p_idx + 1);
                for item in &page.items {
                    check_item(&owner, hc, "personal_stash", lbl.clone(), &path_str, p_idx, &item.base);
                }
            }
        }
    }

    let shared_candidates = discover_shared_stashes(save_root);
    for cand in shared_candidates {
        if !cand.exists {
            continue;
        }
        let p = cand.stash_path.clone();
        let path_str = p.to_string_lossy().to_string();
        let stash = match SharedStash::from_file(&p) {
            Ok(s) => s,
            Err(err) => {
                skipped_files.push(format!("{} ({err})", cand.label));
                continue;
            }
        };
        shared_stashes_scanned += 1;
        for (s_idx, sack) in stash.sacks.iter().enumerate() {
            let lbl = format!("Tab {}", s_idx + 1);
            for item in &sack.items {
                check_item(
                    &cand.label,
                    cand.hardcore,
                    "shared_stash",
                    lbl.clone(),
                    &path_str,
                    s_idx,
                    &item.base,
                );
            }
        }
    }

    let total_matches = matched_raw.len();
    let page: Vec<RawHit> = matched_raw.into_iter().take(limit.max(1)).collect();

    let mut wanted_bitmaps = HashSet::new();
    for hit in &page {
        collect_item_bitmap(&hit.base.item_id, ref_db, &mut wanted_bitmaps);
    }
    let icons = game_dir
        .map(|d| crate::archive::load_tex_icons_as_data_urls(d, &ITEM_ARC_LAYERS, &wanted_bitmaps))
        .unwrap_or_default();

    let hits = page
        .into_iter()
        .map(|hit| {
            let norm_id = normalize_record_path(&hit.base.item_id);
            let entry = ref_db.find_item(&norm_id);
            let base_name = entry
                .map(|e| e.name.clone())
                .unwrap_or_else(|| short_item_label(&norm_id));
            let prefix_name = if hit.base.prefix_id.is_empty() {
                None
            } else {
                let k = normalize_record_path(&hit.base.prefix_id);
                Some(
                    ref_db
                        .affix_names
                        .get(&k)
                        .cloned()
                        .unwrap_or_else(|| short_item_label(&k)),
                )
            };
            let suffix_name = if hit.base.suffix_id.is_empty() {
                None
            } else {
                let k = normalize_record_path(&hit.base.suffix_id);
                Some(
                    ref_db
                        .affix_names
                        .get(&k)
                        .cloned()
                        .unwrap_or_else(|| short_item_label(&k)),
                )
            };
            let component_name = if hit.base.relic_id.is_empty() {
                None
            } else {
                Some(
                    ref_db
                        .find_item(&hit.base.relic_id)
                        .map(|e| e.name.clone())
                        .unwrap_or_else(|| short_item_label(&hit.base.relic_id)),
                )
            };
            let augment_name = if hit.base.enchantment_id.is_empty() {
                None
            } else {
                Some(
                    ref_db
                        .find_item(&hit.base.enchantment_id)
                        .map(|e| e.name.clone())
                        .unwrap_or_else(|| short_item_label(&hit.base.enchantment_id)),
                )
            };
            let mut parts = Vec::new();
            if let Some(ref p) = prefix_name {
                parts.push(p.as_str());
            }
            parts.push(base_name.as_str());
            if let Some(ref s) = suffix_name {
                parts.push(s.as_str());
            }
            let icon_data_url = entry
                .and_then(|e| e.bitmap_path.as_ref())
                .and_then(|bmp| icons.get(bmp).cloned());

            CrossCharItemHit {
                owner_name: hit.owner_name,
                hardcore: hit.hardcore,
                source_kind: hit.source_kind,
                location_label: hit.location_label,
                file_path: hit.file_path,
                container_index: hit.container_index,
                item_id: norm_id,
                display_name: parts.join(" "),
                prefix_name,
                suffix_name,
                component_name,
                augment_name,
                slot: entry.map(|e| e.slot.clone()).unwrap_or_else(|| "Other".to_string()),
                rarity: entry.map(|e| e.rarity.clone()).unwrap_or_else(|| "Common".to_string()),
                level_req: entry.map(|e| e.level_req).unwrap_or(0),
                stack_count: hit.base.stack_count.max(1),
                icon_data_url,
            }
        })
        .collect();

    CrossCharSearchResult {
        total_matches,
        characters_scanned,
        shared_stashes_scanned,
        skipped_files,
        hits,
    }
}
