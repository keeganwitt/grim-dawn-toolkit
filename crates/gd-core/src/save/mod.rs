pub mod header;
pub mod items;
pub mod skills;
pub mod stash;
pub mod ui_stats;
pub mod world;

pub use stash::SharedStash;

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cipher::{GdReader, GdWriter};
use crate::error::{GdError, Result};
use crate::save::header::{CharBio, CharHeader, CharInfo, Uid};
use crate::save::items::{CharInventory, CharStash};
use crate::save::skills::SkillList;
use crate::save::ui_stats::{CharStats, UiSettings};
use crate::save::world::{
    CrucibleTokens, FactionList, MarkerList, NoteList, RespawnList, ShrineList, TeleportList,
    TutorialList,
};

pub const GDC_MAGIC: u32 = 0x5843_4447;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSave {
    pub key_seed: u32,
    pub header: CharHeader,
    pub version: u32,
    pub uid: Uid,
    pub info: CharInfo,
    pub bio: CharBio,
    pub inventory: CharInventory,
    pub stash: CharStash,
    pub respawns: RespawnList,
    pub teleports: TeleportList,
    pub markers: MarkerList,
    pub shrines: ShrineList,
    pub skills: SkillList,
    pub notes: NoteList,
    pub factions: FactionList,
    pub ui: UiSettings,
    pub tutorials: TutorialList,
    pub stats: CharStats,
    pub crucible: Option<CrucibleTokens>,
}

impl CharacterSave {
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let mut reader = GdReader::new(data);
        let key_seed = reader.read_key()?;
        let magic = reader.read_u32(true)?;
        if magic != GDC_MAGIC {
            return Err(GdError::InvalidMagic(magic));
        }
        let header = CharHeader::read(&mut reader)?;
        let header_terminator = reader.read_u32(false)?;
        if header_terminator != 0 {
            return Err(GdError::InvalidBlockTerminator(header_terminator));
        }
        let version = reader.read_u32(true)?;
        if !matches!(version, 6 | 7 | 8) {
            return Err(GdError::UnsupportedVersion {
                context: "character file",
                version,
            });
        }
        let uid = Uid::read(&mut reader)?;
        let info = CharInfo::read(&mut reader)?;
        let bio = CharBio::read(&mut reader)?;
        let inventory = CharInventory::read(&mut reader)?;
        let stash = CharStash::read(&mut reader)?;
        let respawns = RespawnList::read(&mut reader)?;
        let teleports = TeleportList::read(&mut reader)?;
        let markers = MarkerList::read(&mut reader)?;
        let shrines = ShrineList::read(&mut reader)?;
        let skills = SkillList::read(&mut reader)?;
        let notes = NoteList::read(&mut reader)?;
        let factions = FactionList::read(&mut reader)?;
        let ui = UiSettings::read(&mut reader)?;
        let tutorials = TutorialList::read(&mut reader)?;
        let stats = CharStats::read(&mut reader)?;
        let crucible = if version >= 7 {
            Some(CrucibleTokens::read(&mut reader)?)
        } else {
            None
        };
        if reader.remaining() != 0 {
            return Err(GdError::TrailingBytes(reader.remaining()));
        }
        Ok(Self {
            key_seed,
            header,
            version,
            uid,
            info,
            bio,
            inventory,
            stash,
            respawns,
            teleports,
            markers,
            shrines,
            skills,
            notes,
            factions,
            ui,
            tutorials,
            stats,
            crucible,
        })
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        Self::from_bytes(&bytes)
    }

    pub fn to_bytes_with_seed(&self, seed: u32) -> Vec<u8> {
        let mut writer = GdWriter::new(seed);
        writer.write_u32(GDC_MAGIC, true);
        self.header.write(&mut writer);
        writer.write_u32(0, false);
        writer.write_u32(self.version, true);
        self.uid.write(&mut writer);
        self.info.write(&mut writer);
        self.bio.write(&mut writer);
        self.inventory.write(&mut writer);
        self.stash.write(&mut writer);
        self.respawns.write(&mut writer);
        self.teleports.write(&mut writer);
        self.markers.write(&mut writer);
        self.shrines.write(&mut writer);
        self.skills.write(&mut writer);
        self.notes.write(&mut writer);
        self.factions.write(&mut writer);
        self.ui.write(&mut writer);
        self.tutorials.write(&mut writer);
        self.stats.write(&mut writer);
        if self.version >= 7
            && let Some(crucible) = &self.crucible
        {
            crucible.write(&mut writer);
        }
        writer.into_bytes()
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_bytes_with_seed(self.key_seed)
    }
}
