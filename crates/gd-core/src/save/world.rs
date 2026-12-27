use serde::{Deserialize, Serialize};

use crate::cipher::{GdReader, GdWriter};
use crate::error::{GdError, Result};
use crate::save::header::Uid;

fn read_uid_list(reader: &mut GdReader<'_>) -> Result<Vec<Uid>> {
    let count = reader.read_u32(true)? as usize;
    let mut list = Vec::with_capacity(count);
    for _ in 0..count {
        list.push(Uid::read(reader)?);
    }
    Ok(list)
}

fn write_uid_list(writer: &mut GdWriter, list: &[Uid]) {
    writer.write_u32(list.len() as u32, true);
    for uid in list {
        uid.write(writer);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RespawnList {
    pub version: u32,
    pub uid_lists: [Vec<Uid>; 3],
    pub spawns: [Uid; 3],
}

impl RespawnList {
    pub const BLOCK_ID: u32 = 5;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 1 {
            return Err(GdError::UnsupportedVersion {
                context: "respawns",
                version,
            });
        }
        let uid_lists = [
            read_uid_list(reader)?,
            read_uid_list(reader)?,
            read_uid_list(reader)?,
        ];
        let spawns = [Uid::read(reader)?, Uid::read(reader)?, Uid::read(reader)?];
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            uid_lists,
            spawns,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        for list in &self.uid_lists {
            write_uid_list(writer, list);
        }
        for spawn in &self.spawns {
            spawn.write(writer);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeleportList {
    pub version: u32,
    pub uid_lists: [Vec<Uid>; 3],
}

impl TeleportList {
    pub const BLOCK_ID: u32 = 6;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 1 {
            return Err(GdError::UnsupportedVersion {
                context: "teleports",
                version,
            });
        }
        let uid_lists = [
            read_uid_list(reader)?,
            read_uid_list(reader)?,
            read_uid_list(reader)?,
        ];
        reader.read_block_end(block)?;
        Ok(Self { version, uid_lists })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        for list in &self.uid_lists {
            write_uid_list(writer, list);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkerList {
    pub version: u32,
    pub uid_lists: [Vec<Uid>; 3],
}

impl MarkerList {
    pub const BLOCK_ID: u32 = 7;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 1 {
            return Err(GdError::UnsupportedVersion {
                context: "markers",
                version,
            });
        }
        let uid_lists = [
            read_uid_list(reader)?,
            read_uid_list(reader)?,
            read_uid_list(reader)?,
        ];
        reader.read_block_end(block)?;
        Ok(Self { version, uid_lists })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        for list in &self.uid_lists {
            write_uid_list(writer, list);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShrineList {
    pub version: u32,
    pub uid_lists: [Vec<Uid>; 6],
}

impl ShrineList {
    pub const BLOCK_ID: u32 = 17;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 2 {
            return Err(GdError::UnsupportedVersion {
                context: "shrines",
                version,
            });
        }
        let uid_lists = [
            read_uid_list(reader)?,
            read_uid_list(reader)?,
            read_uid_list(reader)?,
            read_uid_list(reader)?,
            read_uid_list(reader)?,
            read_uid_list(reader)?,
        ];
        reader.read_block_end(block)?;
        Ok(Self { version, uid_lists })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        for list in &self.uid_lists {
            write_uid_list(writer, list);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteList {
    pub version: u32,
    pub notes: Vec<String>,
}

impl NoteList {
    pub const BLOCK_ID: u32 = 12;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 1 {
            return Err(GdError::UnsupportedVersion {
                context: "notes",
                version,
            });
        }
        let count = reader.read_u32(true)? as usize;
        let mut notes = Vec::with_capacity(count);
        for _ in 0..count {
            notes.push(reader.read_string()?);
        }
        reader.read_block_end(block)?;
        Ok(Self { version, notes })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u32(self.notes.len() as u32, true);
        for note in &self.notes {
            writer.write_string(note);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Faction {
    pub modified: u8,
    pub unlocked: u8,
    pub value: f32,
    pub positive_boost: f32,
    pub negative_boost: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactionList {
    pub version: u32,
    pub faction: i32,
    pub factions: Vec<Faction>,
}

impl FactionList {
    pub const BLOCK_ID: u32 = 13;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 5 {
            return Err(GdError::UnsupportedVersion {
                context: "factions",
                version,
            });
        }
        let faction = reader.read_i32(true)?;
        let count = reader.read_u32(true)? as usize;
        let mut factions = Vec::with_capacity(count);
        for _ in 0..count {
            factions.push(Faction {
                modified: reader.read_u8()?,
                unlocked: reader.read_u8()?,
                value: reader.read_f32(true)?,
                positive_boost: reader.read_f32(true)?,
                negative_boost: reader.read_f32(true)?,
            });
        }
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            faction,
            factions,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_i32(self.faction, true);
        writer.write_u32(self.factions.len() as u32, true);
        for f in &self.factions {
            writer.write_u8(f.modified);
            writer.write_u8(f.unlocked);
            writer.write_f32(f.value, true);
            writer.write_f32(f.positive_boost, true);
            writer.write_f32(f.negative_boost, true);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialList {
    pub version: u32,
    pub pages: Vec<u32>,
}

impl TutorialList {
    pub const BLOCK_ID: u32 = 15;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 1 {
            return Err(GdError::UnsupportedVersion {
                context: "tutorials",
                version,
            });
        }
        let count = reader.read_u32(true)? as usize;
        let mut pages = Vec::with_capacity(count);
        for _ in 0..count {
            pages.push(reader.read_u32(true)?);
        }
        reader.read_block_end(block)?;
        Ok(Self { version, pages })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u32(self.pages.len() as u32, true);
        for &page in &self.pages {
            writer.write_u32(page, true);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrucibleTokens {
    pub version: u32,
    pub tokens_per_difficulty: [Vec<String>; 3],
}

impl CrucibleTokens {
    pub const BLOCK_ID: u32 = 10;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if version != 2 {
            return Err(GdError::UnsupportedVersion {
                context: "crucible",
                version,
            });
        }
        let mut read_tokens = || -> Result<Vec<String>> {
            let count = reader.read_u32(true)? as usize;
            let mut out = Vec::with_capacity(count);
            for _ in 0..count {
                out.push(reader.read_string()?);
            }
            Ok(out)
        };
        let tokens_per_difficulty = [read_tokens()?, read_tokens()?, read_tokens()?];
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            tokens_per_difficulty,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        for diff_tokens in &self.tokens_per_difficulty {
            writer.write_u32(diff_tokens.len() as u32, true);
            for token in diff_tokens {
                writer.write_string(token);
            }
        }
        writer.write_block_end(patch);
    }
}
