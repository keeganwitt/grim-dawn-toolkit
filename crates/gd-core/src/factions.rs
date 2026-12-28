use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::backup::{BackupEntry, BackupManager};
use crate::error::{GdError, Result};
use crate::save::CharacterSave;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactionAlignment {
    Friendly,
    Hostile,
    Both,
}

#[derive(Debug, Clone, Copy)]
struct FactionMeta {
    index: usize,
    name: &'static str,
    alignment: FactionAlignment,
    expansion: &'static str,
}

// Indices match Grim Dawn's fixed FactionList array in player.gdc (Vanilla -> FoA).
const FACTION_CATALOG: &[FactionMeta] = &[
    FactionMeta { index: 1, name: "Devil's Crossing", alignment: FactionAlignment::Friendly, expansion: "Base" },
    FactionMeta { index: 6, name: "Rovers", alignment: FactionAlignment::Friendly, expansion: "Base" },
    FactionMeta { index: 8, name: "Homestead", alignment: FactionAlignment::Friendly, expansion: "Base" },
    FactionMeta { index: 13, name: "The Black Legion", alignment: FactionAlignment::Friendly, expansion: "Base" },
    FactionMeta { index: 11, name: "Order of Death's Vigil", alignment: FactionAlignment::Both, expansion: "Base" },
    FactionMeta { index: 14, name: "Kymon's Chosen", alignment: FactionAlignment::Both, expansion: "Base" },
    FactionMeta { index: 10, name: "The Outcast", alignment: FactionAlignment::Both, expansion: "Base" },
    FactionMeta { index: 15, name: "Coven of Ugdenbog", alignment: FactionAlignment::Friendly, expansion: "AoM" },
    FactionMeta { index: 16, name: "Barrowholm", alignment: FactionAlignment::Both, expansion: "AoM" },
    FactionMeta { index: 17, name: "Malmouth Resistance", alignment: FactionAlignment::Friendly, expansion: "AoM" },
    FactionMeta { index: 19, name: "Cult of Bysmiel", alignment: FactionAlignment::Friendly, expansion: "FG" },
    FactionMeta { index: 20, name: "Cult of Dreeg", alignment: FactionAlignment::Friendly, expansion: "FG" },
    FactionMeta { index: 21, name: "Cult of Solael", alignment: FactionAlignment::Friendly, expansion: "FG" },
    FactionMeta { index: 23, name: "The Kurn", alignment: FactionAlignment::Friendly, expansion: "FoA" },
    FactionMeta { index: 27, name: "Noktukari", alignment: FactionAlignment::Friendly, expansion: "FoA" },
    FactionMeta { index: 12, name: "Undead", alignment: FactionAlignment::Hostile, expansion: "Base" },
    FactionMeta { index: 5, name: "Beasts", alignment: FactionAlignment::Hostile, expansion: "AoM" },
    FactionMeta { index: 2, name: "Aetherials", alignment: FactionAlignment::Hostile, expansion: "Base" },
    FactionMeta { index: 3, name: "Chthonians", alignment: FactionAlignment::Hostile, expansion: "Base" },
    FactionMeta { index: 4, name: "Cronley's Gang", alignment: FactionAlignment::Hostile, expansion: "Base" },
    FactionMeta { index: 18, name: "Aetherial Vanguard", alignment: FactionAlignment::Hostile, expansion: "AoM" },
    FactionMeta { index: 22, name: "Eldritch Horrors", alignment: FactionAlignment::Hostile, expansion: "FG" },
    FactionMeta { index: 24, name: "Bloodhound", alignment: FactionAlignment::Hostile, expansion: "FoA" },
    FactionMeta { index: 28, name: "Undead of Asterkarn", alignment: FactionAlignment::Hostile, expansion: "FoA" },
    FactionMeta { index: 25, name: "Traps", alignment: FactionAlignment::Hostile, expansion: "FoA" },
    FactionMeta { index: 26, name: "Dread", alignment: FactionAlignment::Hostile, expansion: "FoA" },
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactionStandingView {
    pub index: usize,
    pub name: String,
    pub alignment: FactionAlignment,
    pub expansion: String,
    pub value: i32,
    pub tier: String,
    pub unlocked: bool,
    pub modified: bool,
    pub positive_boost: f32,
    pub negative_boost: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct FactionStandingUpdate {
    pub index: usize,
    pub value: i32,
}

pub fn reputation_tier_name(value: i32) -> &'static str {
    if value <= -20_000 {
        "Nemesis"
    } else if value <= -8_000 {
        "Hated"
    } else if value <= -1_500 {
        "Despised"
    } else if value < 0 {
        "Hostile"
    } else if value >= 25_000 {
        "Revered"
    } else if value >= 10_000 {
        "Honored"
    } else if value >= 5_000 {
        "Respected"
    } else if value >= 1_500 {
        "Friendly"
    } else if value > 0 {
        "Tolerated"
    } else {
        "Neutral"
    }
}

pub fn get_character_factions(save: &CharacterSave) -> Vec<FactionStandingView> {
    let mut out = Vec::new();
    for meta in FACTION_CATALOG {
        let Some(f) = save.factions.factions.get(meta.index) else {
            continue;
        };
        let val = f.value.round() as i32;
        out.push(FactionStandingView {
            index: meta.index,
            name: meta.name.to_string(),
            alignment: meta.alignment,
            expansion: meta.expansion.to_string(),
            value: val,
            tier: reputation_tier_name(val).to_string(),
            unlocked: f.unlocked != 0,
            modified: f.modified != 0,
            positive_boost: f.positive_boost,
            negative_boost: f.negative_boost,
        });
    }
    out
}

pub fn apply_faction_updates_with_backup(
    save_path: &Path,
    expected_sha256: &str,
    updates: &[FactionStandingUpdate],
    backup_manager: &BackupManager,
) -> Result<(BackupEntry, String)> {
    backup_manager.ensure_game_not_running()?;
    if updates.is_empty() {
        return Err(GdError::ValidationFailed(
            "No faction updates provided.".to_string(),
        ));
    }

    let mut save = CharacterSave::from_file(save_path)?;
    let mut changed = 0usize;

    for upd in updates {
        let clamped = upd.value.clamp(-20_000, 25_000);
        let target = save
            .factions
            .factions
            .get_mut(upd.index)
            .ok_or_else(|| {
                GdError::ValidationFailed(format!(
                    "Faction index {} is out of range for this character save.",
                    upd.index
                ))
            })?;
        if (target.value.round() as i32) != clamped {
            target.value = clamped as f32;
            if clamped != 0 {
                target.modified = 1;
                target.unlocked = 1;
            }
            changed += 1;
        }
    }

    if changed == 0 {
        return Err(GdError::ValidationFailed(
            "Faction reputations already match the requested values.".to_string(),
        ));
    }

    backup_manager.apply_save_with_backup(
        save_path,
        expected_sha256,
        &save,
        &format!("Update faction reputation ({changed} faction(s))"),
    )
}
