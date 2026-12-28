use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::archive::{ITEM_ARC_LAYERS, load_tex_icons_as_data_urls};
use crate::backup::{BackupManager, atomic_write};
use crate::cipher::{GdReader, GdWriter};
use crate::discovery::sha256_hex;
use crate::error::{GdError, Result};
use crate::gamedata::normalize_record_path;
use crate::reference::ReferenceDatabase;
use crate::transmog::{TRANSMOG_BLOCK_ID, TRANSMOG_FILE_HEADER};

const BEGIN_BLOCK_MAGIC: [u8; 4] = [0xCE, 0xFA, 0x1D, 0xB0];
const END_BLOCK_MAGIC: [u8; 4] = [0xDE, 0xC0, 0xAD, 0xDE];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulaEntry {
    pub item_id: String,
    pub formula_read: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulasFile {
    pub begin_magic: [u8; 4],
    pub version: u32,
    pub expansion_status: u8,
    pub entries: Vec<FormulaEntry>,
    pub end_magic: [u8; 4],
}

impl FormulasFile {
    pub fn empty(expansion_status: u8) -> Self {
        Self {
            begin_magic: BEGIN_BLOCK_MAGIC,
            version: 3,
            expansion_status,
            entries: Vec::new(),
            end_magic: END_BLOCK_MAGIC,
        }
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let mut pos = 0usize;
        let begin_tag = read_raw_string(data, &mut pos)?;
        if begin_tag != "begin_block" {
            return Err(GdError::ValidationFailed(format!(
                "Invalid formulas file: expected 'begin_block', got '{begin_tag}'."
            )));
        }
        let begin_magic = read_raw_bytes4(data, &mut pos)?;

        let ver_tag = read_raw_string(data, &mut pos)?;
        if ver_tag != "formulasVersion" {
            return Err(GdError::ValidationFailed(format!(
                "Invalid formulas file: expected 'formulasVersion', got '{ver_tag}'."
            )));
        }
        let version = read_raw_u32(data, &mut pos)?;
        if !matches!(version, 2 | 3) {
            return Err(GdError::UnsupportedVersion {
                context: "formulas",
                version,
            });
        }

        let count_tag = read_raw_string(data, &mut pos)?;
        if count_tag != "numEntries" {
            return Err(GdError::ValidationFailed(format!(
                "Invalid formulas file: expected 'numEntries', got '{count_tag}'."
            )));
        }
        let num_entries = read_raw_u32(data, &mut pos)? as usize;

        let expansion_status = if version >= 3 {
            let exp_tag = read_raw_string(data, &mut pos)?;
            if exp_tag != "expansionStatus" {
                return Err(GdError::ValidationFailed(format!(
                    "Invalid formulas file: expected 'expansionStatus', got '{exp_tag}'."
                )));
            }
            read_raw_u8(data, &mut pos)?
        } else {
            0
        };

        let mut entries = Vec::with_capacity(num_entries);
        for _ in 0..num_entries {
            let item_tag = read_raw_string(data, &mut pos)?;
            if item_tag != "itemName" {
                return Err(GdError::ValidationFailed(format!(
                    "Invalid formulas file: expected 'itemName', got '{item_tag}'."
                )));
            }
            let item_id = normalize_record_path(&read_raw_string(data, &mut pos)?);

            let read_tag = read_raw_string(data, &mut pos)?;
            if read_tag != "formulaRead" {
                return Err(GdError::ValidationFailed(format!(
                    "Invalid formulas file: expected 'formulaRead', got '{read_tag}'."
                )));
            }
            let formula_read = read_raw_u32(data, &mut pos)?;
            entries.push(FormulaEntry {
                item_id,
                formula_read,
            });
        }

        let end_tag = read_raw_string(data, &mut pos)?;
        if end_tag != "end_block" {
            return Err(GdError::ValidationFailed(format!(
                "Invalid formulas file: expected 'end_block', got '{end_tag}'."
            )));
        }
        let end_magic = read_raw_bytes4(data, &mut pos)?;

        Ok(Self {
            begin_magic,
            version,
            expansion_status,
            entries,
            end_magic,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64 + self.entries.len() * 88);
        write_raw_string(&mut out, "begin_block");
        out.extend_from_slice(&self.begin_magic);
        write_raw_string(&mut out, "formulasVersion");
        out.extend_from_slice(&self.version.to_le_bytes());
        write_raw_string(&mut out, "numEntries");
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        if self.version >= 3 {
            write_raw_string(&mut out, "expansionStatus");
            out.push(self.expansion_status);
        }
        for entry in &self.entries {
            write_raw_string(&mut out, "itemName");
            write_raw_string(&mut out, &entry.item_id);
            write_raw_string(&mut out, "formulaRead");
            out.extend_from_slice(&entry.formula_read.to_le_bytes());
        }
        write_raw_string(&mut out, "end_block");
        out.extend_from_slice(&self.end_magic);
        out
    }

    pub fn unlocked_set(&self) -> HashSet<String> {
        self.entries
            .iter()
            .map(|e| normalize_record_path(&e.item_id))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransmutesFile {
    pub version: u32,
    pub mod_name: String,
    pub expansion: u8,
    pub groups: BTreeMap<u32, Vec<String>>,
}

impl TransmutesFile {
    pub fn empty(expansion: u8) -> Self {
        Self {
            version: 2,
            mod_name: String::new(),
            expansion,
            groups: BTreeMap::new(),
        }
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self> {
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
        let mod_name = reader.read_string()?;
        let expansion = if version >= 2 { reader.read_u8()? } else { 0 };
        let num_groups = reader.read_u32(true)? as usize;
        let mut groups: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        for _ in 0..num_groups {
            let group_block = reader.read_block_start(0)?;
            let category = reader.read_u32(true)?;
            let count = reader.read_u32(true)? as usize;
            let entry = groups.entry(category).or_default();
            for _ in 0..count {
                let item = normalize_record_path(&reader.read_string()?);
                if !item.is_empty() && !entry.contains(&item) {
                    entry.push(item);
                }
            }
            reader.read_block_end(group_block)?;
        }
        reader.read_block_end(outer)?;
        Ok(Self {
            version,
            mod_name,
            expansion,
            groups,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut writer = GdWriter::new(0);
        writer.write_u32(TRANSMOG_FILE_HEADER, true);
        let outer = writer.write_block_start(TRANSMOG_BLOCK_ID);
        writer.write_u32(self.version, true);
        writer.write_u32(0, false);
        writer.write_string(&self.mod_name);
        if self.version >= 2 {
            writer.write_u8(self.expansion);
        }
        let non_empty: Vec<(u32, &Vec<String>)> = self
            .groups
            .iter()
            .filter(|(_, items)| !items.is_empty())
            .map(|(&cat, items)| (cat, items))
            .collect();
        writer.write_u32(non_empty.len() as u32, true);
        for (cat, items) in non_empty {
            let gpatch = writer.write_block_start(0);
            writer.write_u32(cat, true);
            writer.write_u32(items.len() as u32, true);
            for item in items {
                writer.write_string(item);
            }
            writer.write_block_end(gpatch);
        }
        writer.write_block_end(outer);
        writer.into_bytes()
    }

    pub fn unlocked_set(&self) -> HashSet<String> {
        self.groups
            .values()
            .flat_map(|v| v.iter().cloned())
            .collect()
    }

    pub fn set_unlocked(&mut self, item_id: &str, category: u32, unlocked: bool) -> bool {
        let norm = normalize_record_path(item_id);
        if unlocked {
            let list = self.groups.entry(category).or_default();
            if list.iter().any(|s| s == &norm) {
                false
            } else {
                list.push(norm);
                true
            }
        } else {
            let mut changed = false;
            for list in self.groups.values_mut() {
                let before = list.len();
                list.retain(|s| s != &norm);
                if list.len() != before {
                    changed = true;
                }
            }
            self.groups.retain(|_, list| !list.is_empty());
            changed
        }
    }
}

pub fn transmute_category_for_slot(slot: &str) -> Option<u32> {
    match slot {
        "Head" => Some(1),
        "Chest" => Some(3),
        "Legs" => Some(4),
        "Feet" => Some(5),
        "Hands" => Some(7),
        "Shield" | "Off-Hand" => Some(8),
        "Weapon 1H" | "Weapon 2H" => Some(9),
        "Shoulders" => Some(14),
        "Medal" => Some(15),
        _ => None,
    }
}

pub fn save_base_from_save_root(save_root: &Path) -> PathBuf {
    let is_main = save_root
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("main"));
    if is_main {
        save_root.parent().unwrap_or(save_root).to_path_buf()
    } else {
        save_root.to_path_buf()
    }
}

pub fn formulas_path(save_root: &Path, hardcore: bool) -> PathBuf {
    let base = save_base_from_save_root(save_root);
    base.join(if hardcore {
        "formulas.gsh"
    } else {
        "formulas.gst"
    })
}

pub fn transmutes_path(save_root: &Path, hardcore: bool) -> PathBuf {
    let base = save_base_from_save_root(save_root);
    base.join(if hardcore {
        "transmutes.gsh"
    } else {
        "transmutes.gst"
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionItemView {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub rarity: String,
    pub level_req: u32,
    pub unlocked: bool,
    pub icon_data_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionQueryResult {
    pub file_path: String,
    pub file_exists: bool,
    #[serde(default)]
    pub parse_warning: Option<String>,
    pub total_in_catalog: usize,
    pub total_unlocked: usize,
    pub total_matched: usize,
    pub items: Vec<CollectionItemView>,
}

pub fn query_blueprints_collection(
    save_root: &Path,
    hardcore: bool,
    query: &str,
    rarity: Option<&str>,
    status_filter: Option<&str>,
    limit: usize,
    offset: usize,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> Result<CollectionQueryResult> {
    let path = formulas_path(save_root, hardcore);
    let file_exists = path.is_file();
    let mut parse_warning = None;
    let unlocked_set = if file_exists {
        match fs::read(&path).map_err(GdError::from).and_then(|b| FormulasFile::from_bytes(&b)) {
            Ok(parsed) => parsed.unlocked_set(),
            Err(err) => {
                parse_warning = Some(format!(
                    "Could not parse existing blueprints file ({err}). Showing catalog with 0 unlocked."
                ));
                HashSet::new()
            }
        }
    } else {
        HashSet::new()
    };

    let q = query.trim().to_ascii_lowercase();
    let mut total_in_catalog = 0usize;
    let mut total_unlocked = 0usize;
    let mut matched = Vec::new();

    for item in &ref_db.items {
        if item.slot != "Blueprint" {
            continue;
        }
        total_in_catalog += 1;
        let is_unlocked = unlocked_set.contains(&item.id);
        if is_unlocked {
            total_unlocked += 1;
        }
        if let Some(rf) = rarity
            && !rf.is_empty()
            && !item.rarity.eq_ignore_ascii_case(rf)
        {
            continue;
        }
        match status_filter.unwrap_or("all") {
            "unlocked" if !is_unlocked => continue,
            "locked" if is_unlocked => continue,
            _ => {}
        }
        if !q.is_empty()
            && !item.name.to_ascii_lowercase().contains(&q)
            && !item.id.to_ascii_lowercase().contains(&q)
        {
            continue;
        }
        matched.push((item, is_unlocked));
    }

    let total_matched = matched.len();
    let page: Vec<_> = matched.into_iter().skip(offset).take(limit).collect();
    let icons = load_page_icons(&page, game_dir);

    let items = page
        .into_iter()
        .map(|(item, unlocked)| CollectionItemView {
            id: item.id.clone(),
            name: item.name.clone(),
            slot: item.slot.clone(),
            rarity: item.rarity.clone(),
            level_req: item.level_req,
            unlocked,
            icon_data_url: item
                .bitmap_path
                .as_ref()
                .and_then(|bmp| icons.get(bmp).cloned()),
        })
        .collect();

    Ok(CollectionQueryResult {
        file_path: path.to_string_lossy().to_string(),
        file_exists,
        parse_warning,
        total_in_catalog,
        total_unlocked,
        total_matched,
        items,
    })
}

pub fn set_blueprint_unlocked_with_backup(
    save_root: &Path,
    hardcore: bool,
    blueprint_id: &str,
    unlocked: bool,
    default_expansion_status: u8,
    backup_manager: &BackupManager,
) -> Result<usize> {
    backup_manager.ensure_game_not_running()?;
    let path = formulas_path(save_root, hardcore);
    let mut file = if path.is_file() {
        FormulasFile::from_bytes(&fs::read(&path)?)?
    } else {
        FormulasFile::empty(default_expansion_status)
    };
    let norm = normalize_record_path(blueprint_id);
    if unlocked {
        if !file.entries.iter().any(|e| e.item_id == norm) {
            file.entries.push(FormulaEntry {
                item_id: norm,
                formula_read: 0,
            });
        }
    } else {
        file.entries.retain(|e| e.item_id != norm);
    }

    let encoded = file.to_bytes();
    let _ = FormulasFile::from_bytes(&encoded)?;
    write_collection_file_safely(&path, &encoded, "Update blueprints", backup_manager)?;
    Ok(file.entries.len())
}

pub fn unlock_all_blueprints_with_backup(
    save_root: &Path,
    hardcore: bool,
    ref_db: &ReferenceDatabase,
    default_expansion_status: u8,
    backup_manager: &BackupManager,
) -> Result<usize> {
    backup_manager.ensure_game_not_running()?;
    let path = formulas_path(save_root, hardcore);
    let mut file = if path.is_file() {
        FormulasFile::from_bytes(&fs::read(&path)?)?
    } else {
        FormulasFile::empty(default_expansion_status)
    };
    let mut existing = file.unlocked_set();
    let mut added = 0usize;
    for item in &ref_db.items {
        if item.slot == "Blueprint" && existing.insert(item.id.clone()) {
            file.entries.push(FormulaEntry {
                item_id: item.id.clone(),
                formula_read: 0,
            });
            added += 1;
        }
    }
    let encoded = file.to_bytes();
    let _ = FormulasFile::from_bytes(&encoded)?;
    write_collection_file_safely(
        &path,
        &encoded,
        &format!("Unlock all blueprints (+{added})"),
        backup_manager,
    )?;
    Ok(added)
}

pub fn query_illusions_collection(
    save_root: &Path,
    hardcore: bool,
    slot_filter: Option<&str>,
    query: &str,
    rarity: Option<&str>,
    status_filter: Option<&str>,
    limit: usize,
    offset: usize,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> Result<CollectionQueryResult> {
    let path = transmutes_path(save_root, hardcore);
    let file_exists = path.is_file();
    let mut parse_warning = None;
    let unlocked_set = if file_exists {
        match fs::read(&path).map_err(GdError::from).and_then(|b| TransmutesFile::from_bytes(&b)) {
            Ok(parsed) => parsed.unlocked_set(),
            Err(err) => {
                parse_warning = Some(format!(
                    "Could not parse existing illusions file ({err}). Showing catalog with 0 unlocked."
                ));
                HashSet::new()
            }
        }
    } else {
        HashSet::new()
    };

    let q = query.trim().to_ascii_lowercase();
    let mut total_in_catalog = 0usize;
    let mut total_unlocked = 0usize;
    let mut matched = Vec::new();

    for item in &ref_db.items {
        if transmute_category_for_slot(&item.slot).is_none() {
            continue;
        }
        total_in_catalog += 1;
        let is_unlocked = unlocked_set.contains(&item.id);
        if is_unlocked {
            total_unlocked += 1;
        }
        if let Some(sf) = slot_filter
            && !sf.is_empty()
            && !item.slot.eq_ignore_ascii_case(sf)
        {
            continue;
        }
        if let Some(rf) = rarity
            && !rf.is_empty()
            && !item.rarity.eq_ignore_ascii_case(rf)
        {
            continue;
        }
        match status_filter.unwrap_or("all") {
            "unlocked" if !is_unlocked => continue,
            "locked" if is_unlocked => continue,
            _ => {}
        }
        if !q.is_empty()
            && !item.name.to_ascii_lowercase().contains(&q)
            && !item.id.to_ascii_lowercase().contains(&q)
        {
            continue;
        }
        matched.push((item, is_unlocked));
    }

    let total_matched = matched.len();
    let page: Vec<_> = matched.into_iter().skip(offset).take(limit).collect();
    let icons = load_page_icons(&page, game_dir);

    let items = page
        .into_iter()
        .map(|(item, unlocked)| CollectionItemView {
            id: item.id.clone(),
            name: item.name.clone(),
            slot: item.slot.clone(),
            rarity: item.rarity.clone(),
            level_req: item.level_req,
            unlocked,
            icon_data_url: item
                .bitmap_path
                .as_ref()
                .and_then(|bmp| icons.get(bmp).cloned()),
        })
        .collect();

    Ok(CollectionQueryResult {
        file_path: path.to_string_lossy().to_string(),
        file_exists,
        parse_warning,
        total_in_catalog,
        total_unlocked,
        total_matched,
        items,
    })
}

pub fn set_illusion_unlocked_with_backup(
    save_root: &Path,
    hardcore: bool,
    item_id: &str,
    slot: &str,
    unlocked: bool,
    default_expansion_status: u8,
    backup_manager: &BackupManager,
) -> Result<usize> {
    backup_manager.ensure_game_not_running()?;
    let category = transmute_category_for_slot(slot).ok_or_else(|| {
        GdError::ValidationFailed(format!("Slot '{slot}' cannot be stored as an illusion."))
    })?;
    let path = transmutes_path(save_root, hardcore);
    let mut file = if path.is_file() {
        TransmutesFile::from_bytes(&fs::read(&path)?)?
    } else {
        TransmutesFile::empty(default_expansion_status)
    };
    file.set_unlocked(item_id, category, unlocked);

    let encoded = file.to_bytes();
    let _ = TransmutesFile::from_bytes(&encoded)?;
    write_collection_file_safely(&path, &encoded, "Update illusions", backup_manager)?;
    Ok(file.unlocked_set().len())
}

pub fn unlock_all_illusions_with_backup(
    save_root: &Path,
    hardcore: bool,
    ref_db: &ReferenceDatabase,
    default_expansion_status: u8,
    backup_manager: &BackupManager,
) -> Result<usize> {
    backup_manager.ensure_game_not_running()?;
    let path = transmutes_path(save_root, hardcore);
    let mut file = if path.is_file() {
        TransmutesFile::from_bytes(&fs::read(&path)?)?
    } else {
        TransmutesFile::empty(default_expansion_status)
    };
    let mut added = 0usize;
    for item in &ref_db.items {
        if let Some(cat) = transmute_category_for_slot(&item.slot)
            && file.set_unlocked(&item.id, cat, true)
        {
            added += 1;
        }
    }
    let encoded = file.to_bytes();
    let _ = TransmutesFile::from_bytes(&encoded)?;
    write_collection_file_safely(
        &path,
        &encoded,
        &format!("Unlock all illusions (+{added})"),
        backup_manager,
    )?;
    Ok(added)
}

fn write_collection_file_safely(
    path: &Path,
    encoded: &[u8],
    reason: &str,
    backup_manager: &BackupManager,
) -> Result<()> {
    if path.is_file() {
        let current = fs::read(path)?;
        let hash = sha256_hex(&current);
        let _ = backup_manager.create_backup(path, reason, &hash)?;
    } else if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    atomic_write(path, encoded)?;
    Ok(())
}

fn load_page_icons(
    page: &[(&crate::reference::ItemEntry, bool)],
    game_dir: Option<&Path>,
) -> std::collections::HashMap<String, String> {
    let mut wanted = HashSet::new();
    for (item, _) in page {
        if let Some(ref bmp) = item.bitmap_path {
            wanted.insert(bmp.clone());
        }
    }
    game_dir
        .map(|d| load_tex_icons_as_data_urls(d, &ITEM_ARC_LAYERS, &wanted))
        .unwrap_or_default()
}

fn read_raw_u8(data: &[u8], pos: &mut usize) -> Result<u8> {
    if *pos >= data.len() {
        return Err(GdError::UnexpectedEof {
            offset: *pos,
            needed: 1,
        });
    }
    let b = data[*pos];
    *pos += 1;
    Ok(b)
}

fn read_raw_u32(data: &[u8], pos: &mut usize) -> Result<u32> {
    if *pos + 4 > data.len() {
        return Err(GdError::UnexpectedEof {
            offset: *pos,
            needed: 4,
        });
    }
    let val = u32::from_le_bytes(data[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    Ok(val)
}

fn read_raw_bytes4(data: &[u8], pos: &mut usize) -> Result<[u8; 4]> {
    if *pos + 4 > data.len() {
        return Err(GdError::UnexpectedEof {
            offset: *pos,
            needed: 4,
        });
    }
    let arr: [u8; 4] = data[*pos..*pos + 4].try_into().unwrap();
    *pos += 4;
    Ok(arr)
}

fn read_raw_string(data: &[u8], pos: &mut usize) -> Result<String> {
    let len = read_raw_u32(data, pos)? as usize;
    if len > 16_384 || *pos + len > data.len() {
        return Err(GdError::InvalidLength {
            offset: *pos,
            length: len as u32,
        });
    }
    let s = String::from_utf8_lossy(&data[*pos..*pos + len]).into_owned();
    *pos += len;
    Ok(s)
}

fn write_raw_string(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
