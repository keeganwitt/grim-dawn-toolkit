use serde::{Deserialize, Serialize};

use crate::cipher::{GdReader, GdWriter};
use crate::error::{GdError, Result};

pub const EXPANSION_VANILLA: u8 = 0;
pub const EXPANSION_ASHES_OF_MALMOUTH: u8 = 1;
pub const EXPANSION_FORGOTTEN_GODS: u8 = 3;
pub const EXPANSION_FANGS_OF_ASTERKARN: u8 = 7;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uid(pub [u8; 16]);

impl Uid {
    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        Ok(Self(reader.read_fixed_bytes::<16>()?))
    }

    pub fn write(&self, writer: &mut GdWriter) {
        writer.write_bytes(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharHeader {
    pub version: u32,
    pub name: String,
    pub sex: u8,
    pub class_id: String,
    pub level: u32,
    pub hardcore: u8,
    pub expansion_status: u8,
}

impl CharHeader {
    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let version = reader.read_u32(true)?;
        if !matches!(version, 1 | 2) {
            return Err(GdError::UnsupportedVersion {
                context: "header",
                version,
            });
        }
        let name = reader.read_wide_string()?;
        let sex = reader.read_u8()?;
        let class_id = reader.read_string()?;
        let level = reader.read_u32(true)?;
        let hardcore = reader.read_u8()?;
        let expansion_status = if version >= 2 { reader.read_u8()? } else { 0 };
        Ok(Self {
            version,
            name,
            sex,
            class_id,
            level,
            hardcore,
            expansion_status,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        writer.write_u32(self.version, true);
        writer.write_wide_string(&self.name);
        writer.write_u8(self.sex);
        writer.write_string(&self.class_id);
        writer.write_u32(self.level, true);
        writer.write_u8(self.hardcore);
        if self.version >= 2 {
            writer.write_u8(self.expansion_status);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharInfo {
    pub version: u32,
    pub is_in_main_quest: u8,
    pub has_been_in_game: u8,
    pub difficulty: u8,
    pub greatest_campaign_difficulty: u8,
    pub money: u32,
    pub greatest_crucible_difficulty: u8,
    pub tributes: u32,
    pub compass_state: u8,
    pub loot_mode: u32,
    pub skill_window_help: u8,
    pub alternate_config: u8,
    pub alternate_config_enabled: u8,
    pub texture: String,
    pub loot_filters: Vec<u8>,
}

impl CharInfo {
    pub const BLOCK_ID: u32 = 1;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if !matches!(version, 3 | 4 | 5) {
            return Err(GdError::UnsupportedVersion {
                context: "info",
                version,
            });
        }
        let is_in_main_quest = reader.read_u8()?;
        let has_been_in_game = reader.read_u8()?;
        let difficulty = reader.read_u8()?;
        let greatest_campaign_difficulty = reader.read_u8()?;
        let money = reader.read_u32(true)?;
        let (greatest_crucible_difficulty, tributes) = if version >= 4 {
            (reader.read_u8()?, reader.read_u32(true)?)
        } else {
            (0, 0)
        };
        let compass_state = reader.read_u8()?;
        let loot_mode = if (2..=4).contains(&version) {
            reader.read_u32(true)?
        } else {
            0
        };
        let skill_window_help = reader.read_u8()?;
        let alternate_config = reader.read_u8()?;
        let alternate_config_enabled = reader.read_u8()?;
        let texture = reader.read_string()?;
        let loot_filters = if version >= 5 {
            let count = reader.read_u32(true)? as usize;
            reader.read_byte_vec(count)?
        } else {
            Vec::new()
        };
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            is_in_main_quest,
            has_been_in_game,
            difficulty,
            greatest_campaign_difficulty,
            money,
            greatest_crucible_difficulty,
            tributes,
            compass_state,
            loot_mode,
            skill_window_help,
            alternate_config,
            alternate_config_enabled,
            texture,
            loot_filters,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u8(self.is_in_main_quest);
        writer.write_u8(self.has_been_in_game);
        writer.write_u8(self.difficulty);
        writer.write_u8(self.greatest_campaign_difficulty);
        writer.write_u32(self.money, true);
        if self.version >= 4 {
            writer.write_u8(self.greatest_crucible_difficulty);
            writer.write_u32(self.tributes, true);
        }
        writer.write_u8(self.compass_state);
        if (2..=4).contains(&self.version) {
            writer.write_u32(self.loot_mode, true);
        }
        writer.write_u8(self.skill_window_help);
        writer.write_u8(self.alternate_config);
        writer.write_u8(self.alternate_config_enabled);
        writer.write_string(&self.texture);
        if self.version >= 5 {
            writer.write_u32(self.loot_filters.len() as u32, true);
            writer.write_bytes(&self.loot_filters);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharBio {
    pub version: u32,
    pub level: u32,
    pub experience: u32,
    pub modifier_points: u32,
    pub skill_points: u32,
    pub devotion_points: u32,
    pub total_devotion: u32,
    pub physique: f32,
    pub cunning: f32,
    pub spirit: f32,
    pub health: f32,
    pub energy: f32,
}

impl CharBio {
    pub const BLOCK_ID: u32 = 2;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 8 {
            return Err(GdError::UnsupportedVersion {
                context: "bio",
                version,
            });
        }
        let level = reader.read_u32(true)?;
        let experience = reader.read_u32(true)?;
        let modifier_points = reader.read_u32(true)?;
        let skill_points = reader.read_u32(true)?;
        let devotion_points = reader.read_u32(true)?;
        let total_devotion = reader.read_u32(true)?;
        let physique = reader.read_f32(true)?;
        let cunning = reader.read_f32(true)?;
        let spirit = reader.read_f32(true)?;
        let health = reader.read_f32(true)?;
        let energy = reader.read_f32(true)?;
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            level,
            experience,
            modifier_points,
            skill_points,
            devotion_points,
            total_devotion,
            physique,
            cunning,
            spirit,
            health,
            energy,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u32(self.level, true);
        writer.write_u32(self.experience, true);
        writer.write_u32(self.modifier_points, true);
        writer.write_u32(self.skill_points, true);
        writer.write_u32(self.devotion_points, true);
        writer.write_u32(self.total_devotion, true);
        writer.write_f32(self.physique, true);
        writer.write_f32(self.cunning, true);
        writer.write_f32(self.spirit, true);
        writer.write_f32(self.health, true);
        writer.write_f32(self.energy, true);
        writer.write_block_end(patch);
    }
}
