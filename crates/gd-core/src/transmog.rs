use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::archive::{ITEM_ARC_LAYERS, load_tex_icons_as_data_urls};
use crate::backup::{BackupEntry, BackupManager};
use crate::cipher::GdReader;
use crate::error::{GdError, Result};
use crate::gamedata::normalize_record_path;
use crate::reference::ReferenceDatabase;
use crate::save::CharacterSave;

pub const TRANSMOG_FILE_HEADER: u32 = 1;
pub const TRANSMOG_BLOCK_ID: u32 = 19;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransmogCatalogItem {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub rarity: String,
    pub level_req: u32,
    pub unlocked: bool,
    pub icon_data_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransmogQueryResult {
    pub total: usize,
    pub unlocked_in_slot: usize,
    pub items: Vec<TransmogCatalogItem>,
}

pub fn parse_transmutes_bytes(data: &[u8]) -> Result<HashSet<String>> {
    let mut reader = GdReader::new(data);
    let _seed = reader.read_key()?;
    let header = reader.read_u32(true)?;
    if header != TRANSMOG_FILE_HEADER {
        return Err(GdError::UnsupportedVersion {
            context: "transmutes header",
            version: header,
        });
    }
    let outer = reader.read_block_start(TRANSMOG_BLOCK_ID)?;
    let version = reader.read_u32(true)?;
    if !matches!(version, 1 | 2) {
        return Err(GdError::UnsupportedVersion {
            context: "transmutes",
            version,
        });
    }
    let sentinel = reader.read_u32(false)?;
    if sentinel != 0 {
        return Err(GdError::InvalidBlockTerminator(sentinel));
    }
    let _mod_name = reader.read_string()?;
    if version >= 2 {
        let _expansion = reader.read_u8()?;
    }
    let num_groups = reader.read_u32(true)? as usize;
    let mut unlocked = HashSet::new();
    for _ in 0..num_groups {
        let group_block = reader.read_block_start(0)?;
        let _category = reader.read_u32(true)?;
        let count = reader.read_u32(true)? as usize;
        for _ in 0..count {
            let item = reader.read_string()?;
            if !item.is_empty() {
                unlocked.insert(normalize_record_path(&item));
            }
        }
        reader.read_block_end(group_block)?;
    }
    reader.read_block_end(outer)?;
    Ok(unlocked)
}

pub fn load_unlocked_transmutes_for_character(save_path: &Path, hardcore: bool) -> HashSet<String> {
    let Some(char_dir) = save_path.parent() else {
        return HashSet::new();
    };
    let Some(main_dir) = char_dir.parent() else {
        return HashSet::new();
    };
    let Some(save_base) = main_dir.parent() else {
        return HashSet::new();
    };

    let candidates: &[&str] = if hardcore {
        &["transmutes.gsh", "transmutes.dsh"]
    } else {
        &["transmutes.gst", "transmutes.dst"]
    };

    for file_name in candidates {
        let p = save_base.join(file_name);
        if p.is_file()
            && let Ok(bytes) = std::fs::read(&p)
            && let Ok(set) = parse_transmutes_bytes(&bytes)
        {
            return set;
        }
    }
    HashSet::new()
}

pub fn slot_matches_transmog_target(target_slot: &str, item_slot: &str) -> bool {
    match target_slot {
        "Head" | "Shoulders" | "Chest" | "Hands" | "Legs" | "Feet" => item_slot == target_slot,
        "Weapon 1 Main" | "Weapon 2 Main" | "Main Hand" => {
            matches!(item_slot, "Weapon 1H" | "Weapon 2H")
        }
        "Weapon 1 Off" | "Weapon 2 Off" | "Off Hand" => {
            matches!(item_slot, "Weapon 1H" | "Shield" | "Off-Hand")
        }
        _ => false,
    }
}

pub fn query_transmog_catalog(
    target_slot: &str,
    query: &str,
    rarity: Option<&str>,
    unlocked_filter: Option<&str>,
    limit: usize,
    offset: usize,
    ref_db: &ReferenceDatabase,
    unlocked_set: &HashSet<String>,
    game_dir: Option<&Path>,
) -> TransmogQueryResult {
    let q = query.trim().to_ascii_lowercase();
    let mut unlocked_in_slot = 0usize;
    let mut matched = Vec::new();

    for entry in &ref_db.items {
        if !slot_matches_transmog_target(target_slot, &entry.slot) {
            continue;
        }
        let is_unlocked = unlocked_set.contains(&entry.id);
        if is_unlocked {
            unlocked_in_slot += 1;
        }
        if let Some(rf) = rarity
            && !rf.is_empty()
            && !entry.rarity.eq_ignore_ascii_case(rf)
        {
            continue;
        }
        match unlocked_filter.unwrap_or("all") {
            "unlocked" if !is_unlocked => continue,
            "locked" if is_unlocked => continue,
            _ => {}
        }
        if !q.is_empty()
            && !entry.name.to_ascii_lowercase().contains(&q)
            && !entry.id.to_ascii_lowercase().contains(&q)
        {
            continue;
        }
        matched.push((entry, is_unlocked));
    }

    let total = matched.len();
    let page: Vec<_> = matched.into_iter().skip(offset).take(limit).collect();

    let mut wanted_bitmaps = HashSet::new();
    for (entry, _) in &page {
        if let Some(ref bmp) = entry.bitmap_path {
            wanted_bitmaps.insert(bmp.clone());
        }
    }
    let icons = game_dir
        .map(|d| load_tex_icons_as_data_urls(d, &ITEM_ARC_LAYERS, &wanted_bitmaps))
        .unwrap_or_default();

    let items = page
        .into_iter()
        .map(|(entry, unlocked)| TransmogCatalogItem {
            id: entry.id.clone(),
            name: entry.name.clone(),
            slot: entry.slot.clone(),
            rarity: entry.rarity.clone(),
            level_req: entry.level_req,
            unlocked,
            icon_data_url: entry
                .bitmap_path
                .as_ref()
                .and_then(|bmp| icons.get(bmp).cloned()),
        })
        .collect();

    TransmogQueryResult {
        total,
        unlocked_in_slot,
        items,
    }
}

pub fn apply_transmogs_with_backup(
    save_path: &Path,
    expected_sha256: &str,
    changes: &BTreeMap<String, Option<String>>,
    backup_manager: &BackupManager,
) -> Result<(BackupEntry, String)> {
    backup_manager.ensure_game_not_running()?;
    if changes.is_empty() {
        return Err(GdError::ValidationFailed(
            "No transmog changes specified.".to_string(),
        ));
    }

    let mut save = CharacterSave::from_file(save_path)?;
    let eq = save.inventory.equipment.as_mut().ok_or_else(|| {
        GdError::ValidationFailed("Character has no equipment container.".to_string())
    })?;

    let mut applied = 0usize;
    for (slot_key, maybe_id) in changes {
        let target_item = match slot_key.as_str() {
            "Head" => eq.equipment.get_mut(0),
            "Chest" => eq.equipment.get_mut(2),
            "Legs" => eq.equipment.get_mut(3),
            "Feet" => eq.equipment.get_mut(4),
            "Hands" => eq.equipment.get_mut(5),
            "Shoulders" => eq.equipment.get_mut(9),
            "Weapon 1 Main" => eq.weapon1.get_mut(0),
            "Weapon 1 Off" => eq.weapon1.get_mut(1),
            "Weapon 2 Main" => eq.weapon2.get_mut(0),
            "Weapon 2 Off" => eq.weapon2.get_mut(1),
            other => {
                return Err(GdError::ValidationFailed(format!(
                    "Slot '{other}' does not support visual transmogrification."
                )));
            }
        }
        .ok_or_else(|| GdError::ValidationFailed(format!("Slot '{slot_key}' not found.")))?;

        if target_item.base.item_id.is_empty() {
            return Err(GdError::ValidationFailed(format!(
                "Cannot apply transmog to empty slot '{slot_key}'."
            )));
        }

        let next_transmute = maybe_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(normalize_record_path)
            .unwrap_or_default();

        if target_item.base.transmute_id != next_transmute {
            target_item.base.transmute_id = next_transmute;
            applied += 1;
        }
    }

    if applied == 0 {
        return Err(GdError::ValidationFailed(
            "Selected transmogs already match the character's current illusions.".to_string(),
        ));
    }

    backup_manager.apply_save_with_backup(
        save_path,
        expected_sha256,
        &save,
        &format!("Apply transmogs ({applied} slot(s))"),
    )
}
