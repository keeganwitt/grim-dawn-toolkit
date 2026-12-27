use serde::{Deserialize, Serialize};

use crate::cipher::{GdReader, GdWriter};
use crate::error::{GdError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemBase {
    pub item_id: String,
    pub prefix_id: String,
    pub suffix_id: String,
    pub modifier_id: String,
    pub transmute_id: String,
    pub seed: u32,
    pub relic_id: String,
    pub relic_bonus_id: String,
    pub relic_seed: u32,
    pub enchantment_id: String,
    pub enchantment_level: u32,
    pub enchantment_seed: u32,
    pub ascendant_id: String,
    pub ascendant_2h_id: String,
    pub var1: u32,
    pub stack_count: u32,
    pub rerolls_used: u32,
    pub affix_rerolls_used: u32,
}

impl ItemBase {
    pub fn read(reader: &mut GdReader<'_>, container_version: u32) -> Result<Self> {
        let item_id = reader.read_string()?;
        let prefix_id = reader.read_string()?;
        let suffix_id = reader.read_string()?;
        let modifier_id = reader.read_string()?;
        let transmute_id = reader.read_string()?;
        let seed = reader.read_u32(true)?;
        let relic_id = reader.read_string()?;
        let relic_bonus_id = reader.read_string()?;
        let relic_seed = reader.read_u32(true)?;
        let enchantment_id = reader.read_string()?;
        let enchantment_level = reader.read_u32(true)?;
        let enchantment_seed = reader.read_u32(true)?;
        let (ascendant_id, ascendant_2h_id) = if container_version >= 8 {
            (reader.read_string()?, reader.read_string()?)
        } else {
            (String::new(), String::new())
        };
        let var1 = reader.read_u32(true)?;
        let stack_count = reader.read_u32(true)?;
        let rerolls_used = if container_version >= 8 {
            reader.read_u32(true)?
        } else {
            0
        };
        let affix_rerolls_used = if container_version >= 11 {
            reader.read_u32(true)?
        } else {
            0
        };
        Ok(Self {
            item_id,
            prefix_id,
            suffix_id,
            modifier_id,
            transmute_id,
            seed,
            relic_id,
            relic_bonus_id,
            relic_seed,
            enchantment_id,
            enchantment_level,
            enchantment_seed,
            ascendant_id,
            ascendant_2h_id,
            var1,
            stack_count,
            rerolls_used,
            affix_rerolls_used,
        })
    }

    pub fn write(&self, writer: &mut GdWriter, container_version: u32) {
        writer.write_string(&self.item_id);
        writer.write_string(&self.prefix_id);
        writer.write_string(&self.suffix_id);
        writer.write_string(&self.modifier_id);
        writer.write_string(&self.transmute_id);
        writer.write_u32(self.seed, true);
        writer.write_string(&self.relic_id);
        writer.write_string(&self.relic_bonus_id);
        writer.write_u32(self.relic_seed, true);
        writer.write_string(&self.enchantment_id);
        writer.write_u32(self.enchantment_level, true);
        writer.write_u32(self.enchantment_seed, true);
        if container_version >= 8 {
            writer.write_string(&self.ascendant_id);
            writer.write_string(&self.ascendant_2h_id);
        }
        writer.write_u32(self.var1, true);
        writer.write_u32(self.stack_count, true);
        if container_version >= 8 {
            writer.write_u32(self.rerolls_used, true);
        }
        if container_version >= 11 {
            writer.write_u32(self.affix_rerolls_used, true);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryItem {
    pub base: ItemBase,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquippedItem {
    pub base: ItemBase,
    pub attached: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StashItem {
    pub base: ItemBase,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventorySack {
    pub temp_bool: u8,
    pub items: Vec<InventoryItem>,
}

impl InventorySack {
    pub const BLOCK_ID: u32 = 0;

    pub fn read(reader: &mut GdReader<'_>, container_version: u32) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let temp_bool = reader.read_u8()?;
        let count = reader.read_u32(true)? as usize;
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            let base = ItemBase::read(reader, container_version)?;
            let x = reader.read_i32(true)?;
            let y = reader.read_i32(true)?;
            items.push(InventoryItem { base, x, y });
        }
        reader.read_block_end(block)?;
        Ok(Self { temp_bool, items })
    }

    pub fn write(&self, writer: &mut GdWriter, container_version: u32) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u8(self.temp_bool);
        writer.write_u32(self.items.len() as u32, true);
        for item in &self.items {
            item.base.write(writer, container_version);
            writer.write_i32(item.x, true);
            writer.write_i32(item.y, true);
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquippedContainer {
    pub use_alternate: u8,
    pub equipment: Vec<EquippedItem>,
    pub alternate1: u8,
    pub weapon1: Vec<EquippedItem>,
    pub alternate2: u8,
    pub weapon2: Vec<EquippedItem>,
}

impl EquippedContainer {
    fn read_slots(
        reader: &mut GdReader<'_>,
        container_version: u32,
        count: usize,
    ) -> Result<Vec<EquippedItem>> {
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let base = ItemBase::read(reader, container_version)?;
            let attached = reader.read_u8()?;
            out.push(EquippedItem { base, attached });
        }
        Ok(out)
    }

    pub fn read(reader: &mut GdReader<'_>, container_version: u32) -> Result<Self> {
        let use_alternate = reader.read_u8()?;
        let equipment = Self::read_slots(reader, container_version, 12)?;
        let alternate1 = reader.read_u8()?;
        let weapon1 = Self::read_slots(reader, container_version, 2)?;
        let alternate2 = reader.read_u8()?;
        let weapon2 = Self::read_slots(reader, container_version, 2)?;
        Ok(Self {
            use_alternate,
            equipment,
            alternate1,
            weapon1,
            alternate2,
            weapon2,
        })
    }

    pub fn write(&self, writer: &mut GdWriter, container_version: u32) {
        writer.write_u8(self.use_alternate);
        for item in &self.equipment {
            item.base.write(writer, container_version);
            writer.write_u8(item.attached);
        }
        writer.write_u8(self.alternate1);
        for item in &self.weapon1 {
            item.base.write(writer, container_version);
            writer.write_u8(item.attached);
        }
        writer.write_u8(self.alternate2);
        for item in &self.weapon2 {
            item.base.write(writer, container_version);
            writer.write_u8(item.attached);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharInventory {
    pub version: u32,
    pub flag: u8,
    pub focused: u32,
    pub selected: u32,
    pub sacks: Vec<InventorySack>,
    pub equipment: Option<EquippedContainer>,
}

impl CharInventory {
    pub const BLOCK_ID: u32 = 3;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if !matches!(version, 4 | 8 | 11) {
            return Err(GdError::UnsupportedVersion {
                context: "inventory",
                version,
            });
        }
        let flag = reader.read_u8()?;
        let (focused, selected, sacks, equipment) = if flag != 0 {
            let num_sacks = reader.read_u32(true)? as usize;
            let focused = reader.read_u32(true)?;
            let selected = reader.read_u32(true)?;
            let mut sacks = Vec::with_capacity(num_sacks);
            for _ in 0..num_sacks {
                sacks.push(InventorySack::read(reader, version)?);
            }
            let equipment = EquippedContainer::read(reader, version)?;
            (focused, selected, sacks, Some(equipment))
        } else {
            (0, 0, Vec::new(), None)
        };
        reader.read_block_end(block)?;
        Ok(Self {
            version,
            flag,
            focused,
            selected,
            sacks,
            equipment,
        })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u8(self.flag);
        if self.flag != 0 {
            writer.write_u32(self.sacks.len() as u32, true);
            writer.write_u32(self.focused, true);
            writer.write_u32(self.selected, true);
            for sack in &self.sacks {
                sack.write(writer, self.version);
            }
            if let Some(equipment) = &self.equipment {
                equipment.write(writer, self.version);
            }
        }
        writer.write_block_end(patch);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StashPage {
    pub width: u32,
    pub height: u32,
    pub items: Vec<StashItem>,
    pub border_index: u32,
    pub border_color_index: u32,
    pub symbol_index: u32,
    pub symbol_color_index: u32,
    pub button_name: String,
}

impl StashPage {
    pub const BLOCK_ID: u32 = 0;

    pub fn read(reader: &mut GdReader<'_>, container_version: u32) -> Result<Self> {
        let block = if container_version >= 6 {
            Some(reader.read_block_start(Self::BLOCK_ID)?)
        } else {
            None
        };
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
        if let Some(b) = block {
            reader.read_block_end(b)?;
        }
        Ok(Self {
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

    pub fn write(&self, writer: &mut GdWriter, container_version: u32) {
        let patch = if container_version >= 6 {
            Some(writer.write_block_start(Self::BLOCK_ID))
        } else {
            None
        };
        writer.write_u32(self.width, true);
        writer.write_u32(self.height, true);
        writer.write_u32(self.items.len() as u32, true);
        for item in &self.items {
            item.base.write(writer, container_version);
            writer.write_f32(item.x, true);
            writer.write_f32(item.y, true);
        }
        if container_version >= 10 {
            writer.write_u32(self.border_index, true);
            writer.write_u32(self.border_color_index, true);
            writer.write_u32(self.symbol_index, true);
            writer.write_u32(self.symbol_color_index, true);
            writer.write_wide_string(&self.button_name);
        }
        if let Some(p) = patch {
            writer.write_block_end(p);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharStash {
    pub version: u32,
    pub pages: Vec<StashPage>,
}

impl CharStash {
    pub const BLOCK_ID: u32 = 4;

    pub fn read(reader: &mut GdReader<'_>) -> Result<Self> {
        let block = reader.read_block_start(Self::BLOCK_ID)?;
        let version = reader.read_u32(true)?;
        if !matches!(version, 5 | 6 | 8 | 10 | 11) {
            return Err(GdError::UnsupportedVersion {
                context: "stash",
                version,
            });
        }
        let num_pages = if version >= 6 {
            reader.read_u32(true)? as usize
        } else {
            1
        };
        let mut pages = Vec::with_capacity(num_pages);
        for _ in 0..num_pages {
            pages.push(StashPage::read(reader, version)?);
        }
        reader.read_block_end(block)?;
        Ok(Self { version, pages })
    }

    pub fn write(&self, writer: &mut GdWriter) {
        let patch = writer.write_block_start(Self::BLOCK_ID);
        writer.write_u32(self.version, true);
        if self.version >= 6 {
            writer.write_u32(self.pages.len() as u32, true);
        }
        for page in &self.pages {
            page.write(writer, self.version);
        }
        writer.write_block_end(patch);
    }
}
