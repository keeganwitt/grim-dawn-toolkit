use serde::{Deserialize, Serialize};

use crate::cipher::{GdReader, GdWriter};
use crate::error::{GdError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiWeaponSkill {
    pub primary_skill: String,
    pub secondary_skill: String,
    pub active: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiSlot {
    Skill {
        skill: String,
        is_item_skill: u8,
        item: String,
        equip_location: u32,
    },
    Item {
        item: String,
        bitmap_up: String,
        bitmap_down: String,
        label: String,
    },
    Other {
        slot_type: u32,
    },
}

impl UiSlot {
    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let slot_type = reader.read_u32(true)?;
        match slot_type {
            0 => Ok(Self::Skill {
                skill: reader.read_string()?,
                is_item_skill: reader.read_u8()?,
                item: reader.read_string()?,
                equip_location: reader.read_u32(true)?,
            }),
            4 => Ok(Self::Item {
                item: reader.read_string()?,
                bitmap_up: reader.read_string()?,
                bitmap_down: reader.read_string()?,
                label: reader.read_wide_string()?,
            }),
            other => Ok(Self::Other { slot_type: other }),
        }
    }

    pub fn write(&self, writer: &mut GdWriter) {
        match self {
            Self::Skill {
                skill,
                is_item_skill,
                item,
                equip_location,
            } => {
                writer.write_u32(0, true);
                writer.write_string(skill);
                writer.write_u8(*is_item_skill);
                writer.write_string(item);
                writer.write_u32(*equip_location, true);
            }
            Self::Item {
                item,
                bitmap_up,
                bitmap_down,
                label,
            } => {
                writer.write_u32(4, true);
                writer.write_string(item);
                writer.write_string(bitmap_up);
                writer.write_string(bitmap_down);
                writer.write_wide_string(label);
            }
            Self::Other { slot_type } => {
                writer.write_u32(*slot_type, true);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiSkillSet {
    pub skill_set_id: u32,
    pub slots: Vec<UiSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiSettings {
    pub version: u32,
    pub equipment_selection: u8,
    pub skill_window_selection: u32,
    pub skill_setting_valid: u8,
    pub weapon_skills: [UiWeaponSkill; 5],
    pub slots_per_set: u32,
    pub skill_sets: Vec<UiSkillSet>,
    pub camera_distance: f32,
}

impl UiSettings {
    pub const BLOCK_ID: u32 = 14;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if !matches!(version, 4 | 5 | 6 | 7) {
            return Err(GdError::UnsupportedVersion {
                context: "ui",
                version,
            });
        }
        let equipment_selection = reader.read_u8()?;
        let skill_window_selection = reader.read_u32(true)?;
        let skill_setting_valid = reader.read_u8()?;
        let mut read_weapon = || -> Result<UiWeaponSkill> {
            Ok(UiWeaponSkill {
                primary_skill: reader.read_string()?,
                secondary_skill: reader.read_string()?,
                active: reader.read_u8()?,
            })
        };
        let weapon_skills = [
            read_weapon()?,
            read_weapon()?,
            read_weapon()?,
            read_weapon()?,
            read_weapon()?,
        ];
        let (num_sets, slots_per_set) = if version >= 7 {
            (reader.read_u32(true)? as usize, reader.read_u32(true)?)
        } else {
            let slots = match version {
                6 => 47,
                5 => 46,
                _ => 36,
            };
            (1, slots)
        };
        let mut skill_sets = Vec::with_capacity(num_sets);
        for _ in 0..num_sets {
            let skill_set_id = if version >= 7 {
                reader.read_u32(true)?
            } else {
                0
            };
            let mut slots = Vec::with_capacity(slots_per_set as usize);
            for _ in 0..slots_per_set {
                slots.push(UiSlot::read(reader)?);
            }
            skill_sets.push(UiSkillSet {
                skill_set_id,
                slots,
            });
        }
        let camera_distance = reader.read_f32(true)?;
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            equipment_selection,
            skill_window_selection,
            skill_setting_valid,
            weapon_skills,
            slots_per_set,
            skill_sets,
            camera_distance,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u8(self.equipment_selection);
        writer.write_u32(self.skill_window_selection, true);
        writer.write_u8(self.skill_setting_valid);
        for ws in &self.weapon_skills {
            writer.write_string(&ws.primary_skill);
            writer.write_string(&ws.secondary_skill);
            writer.write_u8(ws.active);
        }
        if self.version >= 7 {
            writer.write_u32(self.skill_sets.len() as u32, true);
            writer.write_u32(self.slots_per_set, true);
        }
        for set in &self.skill_sets {
            if self.version >= 7 {
                writer.write_u32(set.skill_set_id, true);
            }
            for slot in &set.slots {
                slot.write(writer);
            }
        }
        writer.write_f32(self.camera_distance, true);
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DifficultyStats {
    pub greatest_monster_killed_name: String,
    pub greatest_monster_killed_level: u32,
    pub greatest_monster_killed_life_and_mana: u32,
    pub last_monster_hit: String,
    pub last_monster_hit_by: String,
    pub nemesis_kills: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillMapEntry {
    pub skill: String,
    pub active: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharStats {
    pub version: u32,
    pub play_time: u32,
    pub deaths: u32,
    pub kills: u32,
    pub experience_from_kills: u32,
    pub health_potions_used: u32,
    pub mana_potions_used: u32,
    pub max_level: u32,
    pub hits_received: u32,
    pub hits_inflicted: u32,
    pub critical_hits_inflicted: u32,
    pub critical_hits_received: u32,
    pub greatest_damage_inflicted: f32,
    pub stats_difficulty: [DifficultyStats; 3],
    pub champion_kills: u32,
    pub last_hit: f32,
    pub last_hit_by: f32,
    pub greatest_damage_received: f32,
    pub hero_kills: u32,
    pub items_crafted: u32,
    pub relics_crafted: u32,
    pub transcendent_relics_crafted: u32,
    pub mythical_relics_crafted: u32,
    pub shrines_restored: u32,
    pub one_shot_chests_opened: u32,
    pub lore_notes_collected: u32,
    pub survival_greatest_wave: u32,
    pub survival_greatest_score: u32,
    pub survival_defenses_built: u32,
    pub survival_power_ups_activated: u32,
    pub skill_map: Vec<SkillMapEntry>,
    pub endless_souls: u32,
    pub endless_essence: u32,
    pub difficulty_skip: u8,
    pub unknown1: u32,
    pub unknown2: u32,
    pub ascendant_boss_monsters_killed: u32,
    pub hidden_chests_opened: u32,
}

impl CharStats {
    pub const BLOCK_ID: u32 = 16;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if !matches!(version, 7 | 9 | 11 | 12) {
            return Err(GdError::UnsupportedVersion {
                context: "stats",
                version,
            });
        }
        let play_time = reader.read_u32(true)?;
        let deaths = reader.read_u32(true)?;
        let kills = reader.read_u32(true)?;
        let experience_from_kills = reader.read_u32(true)?;
        let health_potions_used = reader.read_u32(true)?;
        let mana_potions_used = reader.read_u32(true)?;
        let max_level = reader.read_u32(true)?;
        let hits_received = reader.read_u32(true)?;
        let hits_inflicted = reader.read_u32(true)?;
        let critical_hits_inflicted = reader.read_u32(true)?;
        let critical_hits_received = reader.read_u32(true)?;
        let greatest_damage_inflicted = reader.read_f32(true)?;
        let mut read_diff = || -> Result<DifficultyStats> {
            Ok(DifficultyStats {
                greatest_monster_killed_name: reader.read_string()?,
                greatest_monster_killed_level: reader.read_u32(true)?,
                greatest_monster_killed_life_and_mana: reader.read_u32(true)?,
                last_monster_hit: reader.read_string()?,
                last_monster_hit_by: reader.read_string()?,
                nemesis_kills: 0,
            })
        };
        let mut stats_difficulty = [read_diff()?, read_diff()?, read_diff()?];
        let champion_kills = reader.read_u32(true)?;
        let last_hit = reader.read_f32(true)?;
        let last_hit_by = reader.read_f32(true)?;
        let greatest_damage_received = reader.read_f32(true)?;
        let hero_kills = reader.read_u32(true)?;
        let items_crafted = reader.read_u32(true)?;
        let relics_crafted = reader.read_u32(true)?;
        let transcendent_relics_crafted = reader.read_u32(true)?;
        let mythical_relics_crafted = reader.read_u32(true)?;
        let shrines_restored = reader.read_u32(true)?;
        let one_shot_chests_opened = reader.read_u32(true)?;
        let lore_notes_collected = reader.read_u32(true)?;
        for diff in &mut stats_difficulty {
            diff.nemesis_kills = reader.read_u32(true)?;
        }
        let (
            survival_greatest_wave,
            survival_greatest_score,
            survival_defenses_built,
            survival_power_ups_activated,
        ) = if version >= 9 {
            (
                reader.read_u32(true)?,
                reader.read_u32(true)?,
                reader.read_u32(true)?,
                reader.read_u32(true)?,
            )
        } else {
            (0, 0, 0, 0)
        };
        let (skill_map, endless_souls, endless_essence, difficulty_skip) = if version >= 11 {
            let count = reader.read_u32(true)? as usize;
            let mut map = Vec::with_capacity(count);
            for _ in 0..count {
                map.push(SkillMapEntry {
                    skill: reader.read_string()?,
                    active: reader.read_u32(true)?,
                });
            }
            (
                map,
                reader.read_u32(true)?,
                reader.read_u32(true)?,
                reader.read_u8()?,
            )
        } else {
            (Vec::new(), 0, 0, 0)
        };
        let unknown1 = reader.read_u32(true)?;
        let unknown2 = reader.read_u32(true)?;
        let (ascendant_boss_monsters_killed, hidden_chests_opened) = if version >= 12 {
            (reader.read_u32(true)?, reader.read_u32(true)?)
        } else {
            (0, 0)
        };
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            play_time,
            deaths,
            kills,
            experience_from_kills,
            health_potions_used,
            mana_potions_used,
            max_level,
            hits_received,
            hits_inflicted,
            critical_hits_inflicted,
            critical_hits_received,
            greatest_damage_inflicted,
            stats_difficulty,
            champion_kills,
            last_hit,
            last_hit_by,
            greatest_damage_received,
            hero_kills,
            items_crafted,
            relics_crafted,
            transcendent_relics_crafted,
            mythical_relics_crafted,
            shrines_restored,
            one_shot_chests_opened,
            lore_notes_collected,
            survival_greatest_wave,
            survival_greatest_score,
            survival_defenses_built,
            survival_power_ups_activated,
            skill_map,
            endless_souls,
            endless_essence,
            difficulty_skip,
            unknown1,
            unknown2,
            ascendant_boss_monsters_killed,
            hidden_chests_opened,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u32(self.play_time, true);
        writer.write_u32(self.deaths, true);
        writer.write_u32(self.kills, true);
        writer.write_u32(self.experience_from_kills, true);
        writer.write_u32(self.health_potions_used, true);
        writer.write_u32(self.mana_potions_used, true);
        writer.write_u32(self.max_level, true);
        writer.write_u32(self.hits_received, true);
        writer.write_u32(self.hits_inflicted, true);
        writer.write_u32(self.critical_hits_inflicted, true);
        writer.write_u32(self.critical_hits_received, true);
        writer.write_f32(self.greatest_damage_inflicted, true);
        for diff in &self.stats_difficulty {
            writer.write_string(&diff.greatest_monster_killed_name);
            writer.write_u32(diff.greatest_monster_killed_level, true);
            writer.write_u32(diff.greatest_monster_killed_life_and_mana, true);
            writer.write_string(&diff.last_monster_hit);
            writer.write_string(&diff.last_monster_hit_by);
        }
        writer.write_u32(self.champion_kills, true);
        writer.write_f32(self.last_hit, true);
        writer.write_f32(self.last_hit_by, true);
        writer.write_f32(self.greatest_damage_received, true);
        writer.write_u32(self.hero_kills, true);
        writer.write_u32(self.items_crafted, true);
        writer.write_u32(self.relics_crafted, true);
        writer.write_u32(self.transcendent_relics_crafted, true);
        writer.write_u32(self.mythical_relics_crafted, true);
        writer.write_u32(self.shrines_restored, true);
        writer.write_u32(self.one_shot_chests_opened, true);
        writer.write_u32(self.lore_notes_collected, true);
        for diff in &self.stats_difficulty {
            writer.write_u32(diff.nemesis_kills, true);
        }
        if self.version >= 9 {
            writer.write_u32(self.survival_greatest_wave, true);
            writer.write_u32(self.survival_greatest_score, true);
            writer.write_u32(self.survival_defenses_built, true);
            writer.write_u32(self.survival_power_ups_activated, true);
        }
        if self.version >= 11 {
            writer.write_u32(self.skill_map.len() as u32, true);
            for entry in &self.skill_map {
                writer.write_string(&entry.skill);
                writer.write_u32(entry.active, true);
            }
            writer.write_u32(self.endless_souls, true);
            writer.write_u32(self.endless_essence, true);
            writer.write_u8(self.difficulty_skip);
        }
        writer.write_u32(self.unknown1, true);
        writer.write_u32(self.unknown2, true);
        if self.version >= 12 {
            writer.write_u32(self.ascendant_boss_monsters_killed, true);
            writer.write_u32(self.hidden_chests_opened, true);
        }
        writer.write_block_end(patch);
    }
}
