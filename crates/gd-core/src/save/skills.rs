use serde::{Deserialize, Serialize};

use crate::cipher::{GdReader, GdWriter};
use crate::error::{GdError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharSkill {
    pub name: String,
    pub level: u32,
    pub enabled: u8,
    pub locked: u8,
    pub devotion_level: u32,
    pub experience: u32,
    pub sub_level: u32,
    pub active_int: u32,
    pub active_byte: u8,
    pub transition: u8,
    pub auto_cast_skill: String,
    pub auto_cast_controller: String,
}

impl CharSkill {
    pub fn read(reader: &mut GdReader<'_>, version: u32) -> Result<Self> {
        if version <= 6 {
            let name = reader.read_string()?;
            let level = reader.read_u32(true)?;
            let enabled = reader.read_u8()?;
            let devotion_level = reader.read_u32(true)?;
            let experience = reader.read_u32(true)?;
            let active_int = reader.read_u32(true)?;
            let locked = reader.read_u8()?;
            let transition = reader.read_u8()?;
            let auto_cast_skill = reader.read_string()?;
            let auto_cast_controller = reader.read_string()?;
            Ok(Self {
                name,
                level,
                enabled,
                locked,
                devotion_level,
                experience,
                sub_level: 0,
                active_int,
                active_byte: 0,
                transition,
                auto_cast_skill,
                auto_cast_controller,
            })
        } else {
            let name = reader.read_string()?;
            let level = reader.read_u32(true)?;
            let enabled = reader.read_u8()?;
            let locked = reader.read_u8()?;
            let devotion_level = reader.read_u32(true)?;
            let experience = reader.read_u32(true)?;
            let sub_level = reader.read_u32(true)?;
            let active_byte = reader.read_u8()?;
            let transition = reader.read_u8()?;
            let auto_cast_skill = reader.read_string()?;
            let auto_cast_controller = reader.read_string()?;
            Ok(Self {
                name,
                level,
                enabled,
                locked,
                devotion_level,
                experience,
                sub_level,
                active_int: 0,
                active_byte,
                transition,
                auto_cast_skill,
                auto_cast_controller,
            })
        }
    }

    pub fn write(&self, writer: &mut GdWriter, version: u32) {
        if version <= 6 {
            writer.write_string(&self.name);
            writer.write_u32(self.level, true);
            writer.write_u8(self.enabled);
            writer.write_u32(self.devotion_level, true);
            writer.write_u32(self.experience, true);
            writer.write_u32(self.active_int, true);
            writer.write_u8(self.locked);
            writer.write_u8(self.transition);
            writer.write_string(&self.auto_cast_skill);
            writer.write_string(&self.auto_cast_controller);
        } else {
            writer.write_string(&self.name);
            writer.write_u32(self.level, true);
            writer.write_u8(self.enabled);
            writer.write_u8(self.locked);
            writer.write_u32(self.devotion_level, true);
            writer.write_u32(self.experience, true);
            writer.write_u32(self.sub_level, true);
            writer.write_u8(self.active_byte);
            writer.write_u8(self.transition);
            writer.write_string(&self.auto_cast_skill);
            writer.write_string(&self.auto_cast_controller);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSkill {
    pub name: String,
    pub auto_cast_skill: String,
    pub auto_cast_controller: String,
    pub item_slot: u32,
    pub item_id: String,
}

impl ItemSkill {
    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        Ok(Self {
            name: reader.read_string()?,
            auto_cast_skill: reader.read_string()?,
            auto_cast_controller: reader.read_string()?,
            item_slot: reader.read_u32(true)?,
            item_id: reader.read_string()?,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        writer.write_string(&self.name);
        writer.write_string(&self.auto_cast_skill);
        writer.write_string(&self.auto_cast_controller);
        writer.write_u32(self.item_slot, true);
        writer.write_string(&self.item_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubSkill {
    pub name: String,
    pub auto_cast_skill: String,
    pub auto_cast_controller: String,
    pub parent_skill: String,
}

impl SubSkill {
    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        Ok(Self {
            name: reader.read_string()?,
            auto_cast_skill: reader.read_string()?,
            auto_cast_controller: reader.read_string()?,
            parent_skill: reader.read_string()?,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        writer.write_string(&self.name);
        writer.write_string(&self.auto_cast_skill);
        writer.write_string(&self.auto_cast_controller);
        writer.write_string(&self.parent_skill);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillList {
    pub version: u32,
    pub skills: Vec<CharSkill>,
    pub masteries_allowed: u32,
    pub skill_reclamation_points_used: u32,
    pub devotion_reclamation_points_used: u32,
    pub item_skills: Vec<ItemSkill>,
    pub sub_skills: Vec<SubSkill>,
}

impl SkillList {
    pub const BLOCK_ID: u32 = 8;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if !matches!(version, 5 | 6 | 7 | 8) {
            return Err(GdError::UnsupportedVersion {
                context: "skills",
                version,
            });
        }
        let skill_count = reader.read_u32(true)? as usize;
        let mut skills = Vec::with_capacity(skill_count);
        for _ in 0..skill_count {
            skills.push(CharSkill::read(reader, version)?);
        }
        let masteries_allowed = reader.read_u32(true)?;
        let skill_reclamation_points_used = reader.read_u32(true)?;
        let devotion_reclamation_points_used = reader.read_u32(true)?;
        let item_skill_count = reader.read_u32(true)? as usize;
        let mut item_skills = Vec::with_capacity(item_skill_count);
        for _ in 0..item_skill_count {
            item_skills.push(ItemSkill::read(reader)?);
        }
        let sub_skills = if version >= 6 {
            let sub_count = reader.read_u32(true)? as usize;
            let mut out = Vec::with_capacity(sub_count);
            for _ in 0..sub_count {
                out.push(SubSkill::read(reader)?);
            }
            out
        } else {
            Vec::new()
        };
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            skills,
            masteries_allowed,
            skill_reclamation_points_used,
            devotion_reclamation_points_used,
            item_skills,
            sub_skills,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u32(self.skills.len() as u32, true);
        for skill in &self.skills {
            skill.write(writer, self.version);
        }
        writer.write_u32(self.masteries_allowed, true);
        writer.write_u32(self.skill_reclamation_points_used, true);
        writer.write_u32(self.devotion_reclamation_points_used, true);
        writer.write_u32(self.item_skills.len() as u32, true);
        for skill in &self.item_skills {
            skill.write(writer);
        }
        if self.version >= 6 {
            writer.write_u32(self.sub_skills.len() as u32, true);
            for skill in &self.sub_skills {
                skill.write(writer);
            }
        }
        writer.write_block_end(patch);
    }
}
