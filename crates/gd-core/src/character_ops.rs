use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::backup::{BackupManager, atomic_write};
use crate::calc::{BuildInput, Difficulty, EQUIP_SLOT_NAMES};
use crate::error::{GdError, Result};
use crate::gamedata::{GameDatabase, normalize_record_path};
use crate::respec::{apply_respec_to_save, speculative_budgets_for_level};
use crate::save::CharacterSave;
use crate::save::header::{
    CharBio, CharHeader, CharInfo, EXPANSION_ASHES_OF_MALMOUTH, EXPANSION_FANGS_OF_ASTERKARN,
    EXPANSION_FORGOTTEN_GODS, EXPANSION_VANILLA, Uid,
};
use crate::save::items::{
    CharInventory, CharStash, EquippedContainer, EquippedItem, InventorySack, ItemBase, StashPage,
};
use crate::save::skills::{CharSkill, SkillList};
use crate::save::ui_stats::{
    CharStats, DifficultyStats, UiSettings, UiSkillSet, UiSlot, UiWeaponSkill,
};
use crate::save::world::{
    CrucibleTokens, Faction, FactionList, MarkerList, NoteList, RespawnList, ShrineList,
    TeleportList, TutorialList,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloneCharacterRequest {
    pub source_save_path: PathBuf,
    pub new_name: String,
    pub hardcore: Option<bool>,
    pub is_male: Option<bool>,
    pub copy_world_progress: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateCharacterRequest {
    pub name: String,
    pub is_male: bool,
    pub hardcore: bool,
    pub level: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateFromBuildRequest {
    pub name: String,
    pub is_male: bool,
    pub hardcore: bool,
    pub build: BuildInput,
}

pub fn validate_character_name(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(GdError::ValidationFailed(
            "Character name cannot be empty.".to_string(),
        ));
    }
    if trimmed.len() > 32
        || trimmed
            .chars()
            .any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(GdError::ValidationFailed(
            "Character name must be 1–32 characters and cannot contain Windows path symbols (\\ / : * ? \" < > |).".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn clone_character(
    req: &CloneCharacterRequest,
    backup_manager: &BackupManager,
) -> Result<PathBuf> {
    backup_manager.ensure_game_not_running()?;
    let new_name = validate_character_name(&req.new_name)?;

    let src_char_dir = req
        .source_save_path
        .parent()
        .ok_or_else(|| GdError::ValidationFailed("Source save has no parent folder.".to_string()))?;
    let save_root = src_char_dir
        .parent()
        .ok_or_else(|| GdError::ValidationFailed("Source folder has no save root.".to_string()))?;

    let target_dir = save_root.join(format!("_{new_name}"));
    if target_dir.exists() {
        return Err(GdError::ValidationFailed(format!(
            "A character folder named '_{new_name}' already exists."
        )));
    }

    let mut save = CharacterSave::from_file(&req.source_save_path)?;
    save.header.name = new_name.clone();
    save.uid = generate_random_uid(&new_name);
    if let Some(hc) = req.hardcore {
        save.header.hardcore = u8::from(hc);
    }
    if let Some(male) = req.is_male {
        save.header.sex = u8::from(male);
    }
    if !req.copy_world_progress {
        save.info.has_been_in_game = 0;
    }

    let encoded = save.to_bytes();
    let _ = CharacterSave::from_bytes(&encoded)?;

    fs::create_dir_all(&target_dir)?;
    if req.copy_world_progress {
        copy_dir_except_player_gdc(src_char_dir, &target_dir)?;
    }
    let dest_save = target_dir.join("player.gdc");
    atomic_write(&dest_save, &encoded)?;
    Ok(dest_save)
}

pub fn create_new_character(
    save_root: &Path,
    req: &CreateCharacterRequest,
    db: &GameDatabase,
    backup_manager: &BackupManager,
) -> Result<PathBuf> {
    backup_manager.ensure_game_not_running()?;
    let name = validate_character_name(&req.name)?;
    let target_dir = save_root.join(format!("_{name}"));
    if target_dir.exists() {
        return Err(GdError::ValidationFailed(format!(
            "A character folder named '_{name}' already exists."
        )));
    }

    let save = build_blank_character_save(save_root, &name, req.is_male, req.hardcore, req.level, db);
    let encoded = save.to_bytes();
    let _ = CharacterSave::from_bytes(&encoded)?;

    fs::create_dir_all(&target_dir)?;
    let dest_save = target_dir.join("player.gdc");
    atomic_write(&dest_save, &encoded)?;
    Ok(dest_save)
}

pub fn create_character_from_build(
    save_root: &Path,
    req: &CreateFromBuildRequest,
    db: &GameDatabase,
    backup_manager: &BackupManager,
) -> Result<PathBuf> {
    backup_manager.ensure_game_not_running()?;
    let name = validate_character_name(&req.name)?;
    let target_dir = save_root.join(format!("_{name}"));
    if target_dir.exists() {
        return Err(GdError::ValidationFailed(format!(
            "A character folder named '_{name}' already exists."
        )));
    }

    let level = req.build.level.clamp(1, 100);
    let mut base_save =
        build_blank_character_save(save_root, &name, req.is_male, req.hardcore, level, db);

    let diff_u8 = match req.build.difficulty {
        Difficulty::Normal => 0,
        Difficulty::Elite => 1,
        Difficulty::Ultimate => 2,
    };
    base_save.info.difficulty = diff_u8;
    base_save.info.greatest_campaign_difficulty = diff_u8;

    let mut save = apply_respec_to_save(&base_save, &req.build.draft, db)?;

    if let Some(eq) = save.inventory.equipment.as_mut() {
        let mut seed_counter = generate_item_seed();
        let mut next_seed = || {
            seed_counter = seed_counter.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) | 1;
            seed_counter
        };
        for (slot_name, raw_id) in &req.build.equipped_items {
            if raw_id.trim().is_empty() {
                continue;
            }
            let target = match slot_name.as_str() {
                "Main Hand" => eq.weapon1.get_mut(0),
                "Off Hand" => eq.weapon1.get_mut(1),
                other => EQUIP_SLOT_NAMES[..12]
                    .iter()
                    .position(|&s| s == other)
                    .and_then(|idx| eq.equipment.get_mut(idx)),
            };
            let Some(slot_ref) = target else {
                continue;
            };
            let comp = req
                .build
                .slot_components
                .get(slot_name)
                .filter(|s| !s.trim().is_empty())
                .map(|s| normalize_record_path(s))
                .unwrap_or_default();
            let aug = req
                .build
                .slot_augments
                .get(slot_name)
                .filter(|s| !s.trim().is_empty())
                .map(|s| normalize_record_path(s))
                .unwrap_or_default();
            slot_ref.base = ItemBase {
                item_id: normalize_record_path(raw_id),
                prefix_id: String::new(),
                suffix_id: String::new(),
                modifier_id: String::new(),
                transmute_id: String::new(),
                seed: next_seed(),
                relic_seed: if comp.is_empty() { 0 } else { next_seed() },
                relic_id: comp.clone(),
                relic_bonus_id: String::new(),
                enchantment_seed: if aug.is_empty() { 0 } else { next_seed() },
                enchantment_id: aug,
                enchantment_level: 0,
                ascendant_id: String::new(),
                ascendant_2h_id: String::new(),
                var1: if comp.is_empty() { 0 } else { 1 },
                stack_count: 1,
                rerolls_used: 0,
                affix_rerolls_used: 0,
            };
            slot_ref.attached = 1;
        }
    }

    let encoded = save.to_bytes();
    let _ = CharacterSave::from_bytes(&encoded)?;

    fs::create_dir_all(&target_dir)?;
    let dest_save = target_dir.join("player.gdc");
    atomic_write(&dest_save, &encoded)?;
    Ok(dest_save)
}

pub fn update_character_currency(
    save_path: &Path,
    expected_sha256: &str,
    money: u32,
    tributes: Option<u32>,
    backup_manager: &BackupManager,
) -> Result<(crate::backup::BackupEntry, String)> {
    backup_manager.ensure_game_not_running()?;
    let mut save = CharacterSave::from_file(save_path)?;
    let next_tributes = tributes.unwrap_or(save.info.tributes);
    if save.info.money == money && save.info.tributes == next_tributes {
        return Err(GdError::ValidationFailed(
            "Iron Bits and Tributes already match the requested values.".to_string(),
        ));
    }
    save.info.money = money;
    save.info.tributes = next_tributes;
    backup_manager.apply_save_with_backup(
        save_path,
        expected_sha256,
        &save,
        &format!("Update currency (Iron Bits={money}, Tributes={next_tributes})"),
    )
}

fn build_blank_character_save(
    save_root: &Path,
    name: &str,
    is_male: bool,
    hardcore: bool,
    raw_level: u32,
    db: &GameDatabase,
) -> CharacterSave {
    let level = raw_level.clamp(1, 100);
    let template = find_template_save(save_root);

    let has_foa = db
        .expansions_detected
        .iter()
        .any(|e| e.contains("Asterkarn"));
    let has_fg = db
        .expansions_detected
        .iter()
        .any(|e| e.contains("Forgotten"));
    let has_aom = db
        .expansions_detected
        .iter()
        .any(|e| e.contains("Malmouth"));

    let (
        file_version,
        header_version,
        expansion_status,
        info_version,
        inv_version,
        stash_version,
        skills_version,
        ui_version,
        stats_version,
        loot_filter_len,
        faction_count,
        slots_per_set,
    ) = if let Some(ref tpl) = template {
        (
            tpl.version,
            tpl.header.version,
            tpl.header.expansion_status,
            tpl.info.version,
            tpl.inventory.version,
            tpl.stash.version,
            tpl.skills.version,
            tpl.ui.version,
            tpl.stats.version,
            tpl.info.loot_filters.len().max(39),
            tpl.factions.factions.len(),
            tpl.ui.slots_per_set,
        )
    } else if has_foa {
        (8, 2, EXPANSION_FANGS_OF_ASTERKARN, 5, 11, 11, 8, 7, 12, 39, 32, 46)
    } else if has_fg {
        (8, 2, EXPANSION_FORGOTTEN_GODS, 5, 8, 10, 6, 7, 11, 39, 28, 46)
    } else if has_aom {
        (7, 2, EXPANSION_ASHES_OF_MALMOUTH, 5, 4, 6, 5, 5, 9, 39, 24, 46)
    } else {
        (6, 1, EXPANSION_VANILLA, 3, 4, 5, 5, 4, 7, 0, 18, 36)
    };

    let (earned_attrs, earned_skills, earned_devotion, max_masteries) = if level == 1 {
        (0, 0, 0, 0)
    } else {
        speculative_budgets_for_level(level, db.max_devotion_points)
    };

    let empty_uid = Uid([0; 16]);
    let empty_diff = || DifficultyStats {
        greatest_monster_killed_name: String::new(),
        greatest_monster_killed_level: 0,
        greatest_monster_killed_life_and_mana: 0,
        last_monster_hit: String::new(),
        last_monster_hit_by: String::new(),
        nemesis_kills: 0,
    };
    let empty_weapon = || UiWeaponSkill {
        primary_skill: String::new(),
        secondary_skill: String::new(),
        active: 0,
    };
    let empty_eq = || EquippedItem {
        base: ItemBase {
            item_id: String::new(),
            prefix_id: String::new(),
            suffix_id: String::new(),
            modifier_id: String::new(),
            transmute_id: String::new(),
            seed: 0,
            relic_id: String::new(),
            relic_bonus_id: String::new(),
            relic_seed: 0,
            enchantment_id: String::new(),
            enchantment_level: 0,
            enchantment_seed: 0,
            ascendant_id: String::new(),
            ascendant_2h_id: String::new(),
            var1: 0,
            stack_count: 0,
            rerolls_used: 0,
            affix_rerolls_used: 0,
        },
        attached: 0,
    };

    let mut loot_filters = if info_version >= 5 {
        vec![1u8; loot_filter_len]
    } else {
        Vec::new()
    };
    if let Some(ref tpl) = template
        && !tpl.info.loot_filters.is_empty()
    {
        loot_filters = tpl.info.loot_filters.clone();
    }

    let factions = (0..faction_count)
        .map(|_| Faction {
            modified: 0,
            unlocked: 0,
            value: 0.0,
            positive_boost: 0.0,
            negative_boost: 0.0,
        })
        .collect();

    let ui_slots: Vec<UiSlot> = (0..slots_per_set)
        .map(|_| UiSlot::Other { slot_type: u32::MAX })
        .collect();

    CharacterSave {
        key_seed: 0,
        header: CharHeader {
            version: header_version,
            name: name.to_string(),
            sex: u8::from(is_male),
            class_id: String::new(),
            level,
            hardcore: u8::from(hardcore),
            expansion_status,
        },
        version: file_version,
        uid: generate_random_uid(name),
        info: CharInfo {
            version: info_version,
            is_in_main_quest: 1,
            has_been_in_game: 0,
            difficulty: 0,
            greatest_campaign_difficulty: 0,
            money: 0,
            greatest_crucible_difficulty: 0,
            tributes: 0,
            compass_state: 3,
            loot_mode: 0,
            skill_window_help: 1,
            alternate_config: 0,
            alternate_config_enabled: 0,
            texture: String::new(),
            loot_filters,
        },
        bio: CharBio {
            version: 8,
            level,
            experience: 0,
            modifier_points: earned_attrs,
            skill_points: earned_skills,
            devotion_points: earned_devotion,
            total_devotion: earned_devotion,
            physique: db.base_physique as f32,
            cunning: db.base_cunning as f32,
            spirit: db.base_spirit as f32,
            health: 250.0 + level as f32 * 25.0,
            energy: 250.0 + level as f32 * 10.0,
        },
        inventory: CharInventory {
            version: inv_version,
            flag: 1,
            focused: 0,
            selected: 0,
            sacks: vec![InventorySack {
                temp_bool: 0,
                items: Vec::new(),
            }],
            equipment: Some(EquippedContainer {
                use_alternate: 0,
                equipment: (0..12).map(|_| empty_eq()).collect(),
                alternate1: 0,
                weapon1: (0..2).map(|_| empty_eq()).collect(),
                alternate2: 0,
                weapon2: (0..2).map(|_| empty_eq()).collect(),
            }),
        },
        stash: CharStash {
            version: stash_version,
            pages: vec![StashPage {
                width: 10,
                height: 18,
                items: Vec::new(),
                border_index: 0,
                border_color_index: 0,
                symbol_index: 0,
                symbol_color_index: 0,
                button_name: String::new(),
            }],
        },
        respawns: RespawnList {
            version: 1,
            uid_lists: [Vec::new(), Vec::new(), Vec::new()],
            spawns: [empty_uid.clone(), empty_uid.clone(), empty_uid],
        },
        teleports: TeleportList {
            version: 1,
            uid_lists: [Vec::new(), Vec::new(), Vec::new()],
        },
        markers: MarkerList {
            version: 1,
            uid_lists: [Vec::new(), Vec::new(), Vec::new()],
        },
        shrines: ShrineList {
            version: 2,
            uid_lists: [
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ],
        },
        skills: SkillList {
            version: skills_version,
            skills: vec![CharSkill {
                name: "records/skills/default/defaultweaponattack.dbr".to_string(),
                level: 1,
                enabled: 1,
                locked: 0,
                devotion_level: 0,
                experience: 0,
                sub_level: 0,
                active_int: 0,
                active_byte: 0,
                transition: 0,
                auto_cast_skill: String::new(),
                auto_cast_controller: String::new(),
            }],
            masteries_allowed: max_masteries,
            skill_reclamation_points_used: 0,
            devotion_reclamation_points_used: 0,
            item_skills: Vec::new(),
            sub_skills: Vec::new(),
        },
        notes: NoteList {
            version: 1,
            notes: Vec::new(),
        },
        factions: FactionList {
            version: 5,
            faction: 0,
            factions,
        },
        ui: UiSettings {
            version: ui_version,
            equipment_selection: 0,
            skill_window_selection: 0,
            skill_setting_valid: 1,
            weapon_skills: [
                empty_weapon(),
                empty_weapon(),
                empty_weapon(),
                empty_weapon(),
                empty_weapon(),
            ],
            slots_per_set,
            skill_sets: vec![UiSkillSet {
                skill_set_id: 0,
                slots: ui_slots,
            }],
            camera_distance: 35.0,
        },
        tutorials: TutorialList {
            version: 1,
            pages: Vec::new(),
        },
        stats: CharStats {
            version: stats_version,
            play_time: 0,
            deaths: 0,
            kills: 0,
            experience_from_kills: 0,
            health_potions_used: 0,
            mana_potions_used: 0,
            max_level: level,
            hits_received: 0,
            hits_inflicted: 0,
            critical_hits_inflicted: 0,
            critical_hits_received: 0,
            greatest_damage_inflicted: 0.0,
            stats_difficulty: [empty_diff(), empty_diff(), empty_diff()],
            champion_kills: 0,
            last_hit: 0.0,
            last_hit_by: 0.0,
            greatest_damage_received: 0.0,
            hero_kills: 0,
            items_crafted: 0,
            relics_crafted: 0,
            transcendent_relics_crafted: 0,
            mythical_relics_crafted: 0,
            shrines_restored: 0,
            one_shot_chests_opened: 0,
            lore_notes_collected: 0,
            survival_greatest_wave: 0,
            survival_greatest_score: 0,
            survival_defenses_built: 0,
            survival_power_ups_activated: 0,
            skill_map: Vec::new(),
            endless_souls: 0,
            endless_essence: 0,
            difficulty_skip: 0,
            unknown1: 0,
            unknown2: 0,
            ascendant_boss_monsters_killed: 0,
            hidden_chests_opened: 0,
        },
        crucible: if file_version >= 7 {
            Some(CrucibleTokens {
                version: 2,
                tokens_per_difficulty: [Vec::new(), Vec::new(), Vec::new()],
            })
        } else {
            None
        },
    }
}

fn find_template_save(save_root: &Path) -> Option<CharacterSave> {
    let entries = fs::read_dir(save_root).ok()?;
    let mut best: Option<CharacterSave> = None;
    for entry in entries.flatten() {
        let gdc = entry.path().join("player.gdc");
        if gdc.is_file()
            && let Ok(parsed) = CharacterSave::from_file(&gdc)
        {
            let replace = match &best {
                None => true,
                Some(curr) => {
                    (parsed.version, parsed.inventory.version, parsed.stats.version)
                        > (curr.version, curr.inventory.version, curr.stats.version)
                }
            };
            if replace {
                best = Some(parsed);
            }
        }
    }
    best
}

fn copy_dir_except_player_gdc(src: &Path, dst: &Path) -> Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if path.is_file() && name.eq_ignore_ascii_case("player.gdc") {
            continue;
        }
        let target = dst.join(&name);
        if path.is_dir() {
            fs::create_dir_all(&target)?;
            copy_dir_except_player_gdc(&path, &target)?;
        } else if path.is_file() {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

fn generate_random_uid(salt: &str) -> Uid {
    let nanos = OffsetDateTime::now_utc().unix_timestamp_nanos();
    let mut hasher = Sha256::new();
    hasher.update(nanos.to_le_bytes());
    hasher.update(std::process::id().to_le_bytes());
    hasher.update(salt.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    Uid(bytes)
}

fn generate_item_seed() -> u32 {
    let nanos = OffsetDateTime::now_utc().unix_timestamp_nanos() as u64;
    let mixed = (nanos ^ (nanos >> 21) ^ nanos.wrapping_mul(0x9e37_79b9_7f4a_7c15)) as u32;
    mixed | 1
}
