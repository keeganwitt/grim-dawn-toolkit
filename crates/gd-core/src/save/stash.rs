use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cipher::{GdReader, GdWriter};
use crate::error::{GdError, Result};
use crate::save::items::{ItemBase, StashItem, StashPage};

pub const SHARED_STASH_HEADER: u32 = 2;
pub const SHARED_STASH_BLOCK_ID: u32 = 18;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedStash {
    pub key_seed: u32,
    pub version: u32,
    pub mod_name: String,
    pub expansion_status: u8,
    pub sacks: Vec<StashPage>,
}

impl SharedStash {
    pub fn new_empty(version: u32, expansion_status: u8) -> Self {
        Self {
            key_seed: 0,
            version,
            mod_name: String::new(),
            expansion_status,
            sacks: vec![StashPage {
                width: 10,
                height: 18,
                items: Vec::new(),
                border_index: 0,
                border_color_index: 0,
                symbol_index: 0,
                symbol_color_index: 0,
                button_name: String::new(),
            }],
        }
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let mut reader = GdReader::new(data);
        let key_seed = reader.read_key()?;
        let header = reader.read_u32(true)?;
        if header != SHARED_STASH_HEADER {
            return Err(GdError::UnsupportedVersion {
                context: "shared stash header",
                version: header,
            });
        }
        let block = reader.read_block_start(SHARED_STASH_BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if !matches!(version, 4 | 5 | 8 | 10 | 11) {
            return Err(GdError::UnsupportedVersion {
                context: "shared stash",
                version,
            });
        }
        // Grim Dawn stores an un-updated zero sentinel right after the stash version.
        let sentinel = reader.read_u32(false)?;
        if sentinel != 0 {
            return Err(GdError::InvalidBlockTerminator(sentinel));
        }
        let mod_name = reader.read_string()?;
        let expansion_status = if version >= 5 { reader.read_u8()? } else { 0 };
        let num_sacks = reader.read_u32(true)? as usize;
        let mut sacks = Vec::with_capacity(num_sacks);
        for _ in 0..num_sacks {
            sacks.push(read_shared_sack(&mut reader, version)?);
        }
        reader.read_block_end(block)?;
        if reader.remaining() != 0 {
            return Err(GdError::TrailingBytes(reader.remaining()));
        }
        Ok(Self {
            key_seed,
            version,
            mod_name,
            expansion_status,
            sacks,
        })
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        Self::from_bytes(&bytes)
    }

    pub fn to_bytes_with_seed(&self, seed: u32) -> Vec<u8> {
        let mut writer = GdWriter::new(seed);
        writer.write_u32(SHARED_STASH_HEADER, true);
        let outer = writer.write_block_start(SHARED_STASH_BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u32(0, false);
        writer.write_string(&self.mod_name);
        if self.version >= 5 {
            writer.write_u8(self.expansion_status);
        }
        writer.write_u32(self.sacks.len() as u32, true);
        for sack in &self.sacks {
            write_shared_sack(sack, &mut writer, self.version);
        }
        writer.write_block_end(outer);
        writer.into_bytes()
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_bytes_with_seed(self.key_seed)
    }
}

fn read_shared_sack(reader: &mut GdReader<'_>, container_version: u32) -> Result<StashPage> {
    // Unlike CharStash v5 in player.gdc, every shared transfer stash sack is wrapped in block 0.
    let block = reader.read_block_start(StashPage::BLOCK_ID)?;
    let width = reader.read_u32(true)?;
    let height = reader.read_u32(true)?;
    let count = reader.read_u32(true)? as usize;
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let base = ItemBase::read(reader, container_version)?;
        let x = reader.read_f32(true)?;
        let y = reader.read_f32(true)?;
        items.push(StashItem { base, x, y });
    }
    let (border_index, border_color_index, symbol_index, symbol_color_index, button_name) =
        if container_version >= 10 {
            (
                reader.read_u32(true)?,
                reader.read_u32(true)?,
                reader.read_u32(true)?,
                reader.read_u32(true)?,
                reader.read_wide_string()?,
            )
        } else {
            (0, 0, 0, 0, String::new())
        };
    reader.read_block_end(block)?;
    Ok(StashPage {
        width,
        height,
        items,
        border_index,
        border_color_index,
        symbol_index,
        symbol_color_index,
        button_name,
    })
}

fn write_shared_sack(page: &StashPage, writer: &mut GdWriter, container_version: u32) {
    let patch = writer.write_block_start(StashPage::BLOCK_ID);
    writer.write_u32(page.width, true);
    writer.write_u32(page.height, true);
    writer.write_u32(page.items.len() as u32, true);
    for item in &page.items {
        item.base.write(writer, container_version);
        writer.write_f32(item.x, true);
        writer.write_f32(item.y, true);
    }
    if container_version >= 10 {
        writer.write_u32(page.border_index, true);
        writer.write_u32(page.border_color_index, true);
        writer.write_u32(page.symbol_index, true);
        writer.write_u32(page.symbol_color_index, true);
        writer.write_wide_string(&page.button_name);
    }
    writer.write_block_end(patch);
}
