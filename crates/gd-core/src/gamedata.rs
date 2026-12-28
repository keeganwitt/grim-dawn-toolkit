use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{GdError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub mastery_index: u32,
    pub is_mastery_bar: bool,
    pub is_transmuter: bool,
    pub is_modifier: bool,
    pub tier: u32,
    pub required_mastery_points: u32,
    pub max_level: u32,
    pub ultimate_level: u32,
    pub dependencies: Vec<String>,
    pub dependency_all: bool,
    pub connector_from: Option<String>,
    pub pos_x: i32,
    pub pos_y: i32,
    pub is_circular: bool,
    pub icon_up: Option<String>,
    pub icon_down: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasteryDef {
    pub index: u32,
    pub tree_id: String,
    pub name: String,
    pub mastery_bar_skill_id: String,
    pub max_mastery_level: u32,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub portrait: Option<String>,
    pub skills: Vec<SkillDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevotionStarDef {
    pub index: u32,
    pub skill_id: String,
    pub name: String,
    pub description: String,
    pub pos_x: i32,
    pub pos_y: i32,
    pub has_celestial_power: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstellationDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub required_affinities: BTreeMap<String, u32>,
    pub granted_affinities: BTreeMap<String, u32>,
    pub stars: Vec<DevotionStarDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameDatabase {
    pub game_dir: Option<PathBuf>,
    pub expansions_detected: Vec<String>,
    pub base_physique: u32,
    pub base_cunning: u32,
    pub base_spirit: u32,
    pub attribute_points_per_click: u32,
    pub max_devotion_points: u32,
    pub mastery_tier_levels: Vec<u32>,
    pub masteries: Vec<MasteryDef>,
    pub class_names: BTreeMap<String, String>,
    pub constellations: Vec<ConstellationDef>,
}

const GAME_DB_CACHE_VERSION: u32 = 4;

impl GameDatabase {
    pub fn load_from_game_dir(game_dir: impl AsRef<Path>) -> Result<Self> {
        Self::load_or_build_with_progress(game_dir, None, |_, _| {})
    }

    pub fn load_or_build_with_progress<F>(
        game_dir: impl AsRef<Path>,
        cache_dir: Option<&Path>,
        mut on_progress: F,
    ) -> Result<Self>
    where
        F: FnMut(u8, &str),
    {
        let root = game_dir.as_ref();
        let fingerprint = crate::archive::compute_game_dir_fingerprint(root);
        let cache_file = cache_dir.map(|d| {
            d.join(format!(
                "game_db_v{GAME_DB_CACHE_VERSION}_{}.json",
                &fingerprint[..16]
            ))
        });

        on_progress(5, "Checking local Grim Dawn cache…");
        if let Some(ref path) = cache_file
            && path.is_file()
            && let Ok(bytes) = std::fs::read(path)
            && let Ok(cached) = serde_json::from_slice::<GameDatabase>(&bytes)
            && cached.game_dir.as_deref() == Some(root)
        {
            on_progress(100, "Loaded game database from cache");
            return Ok(cached);
        }

        let mut tags: HashMap<String, String> = HashMap::new();
        let mut records: HashMap<String, DbrRecord> = HashMap::new();
        let mut expansions_detected = Vec::new();

        let layers: [(&str, &str, &str, u8); 4] = [
            ("Base Game", "database/database.arz", "resources/Text_EN.arc", 20),
            (
                "Ashes of Malmouth",
                "gdx1/database/GDX1.arz",
                "gdx1/resources/Text_EN.arc",
                40,
            ),
            (
                "Forgotten Gods",
                "gdx2/database/GDX2.arz",
                "gdx2/resources/Text_EN.arc",
                58,
            ),
            (
                "Fangs of Asterkarn",
                "gdx3/database/GDX3.arz",
                "gdx3/resources/Text_EN.arc",
                75,
            ),
        ];

        for (idx, (label, arz_rel, arc_rel, pct)) in layers.into_iter().enumerate() {
            let arz_path = root.join(arz_rel);
            if arz_path.is_file() {
                on_progress(pct, &format!("Reading {label} database…"));
                match load_arz_filtered(&arz_path, &mut records) {
                    Ok(()) => expansions_detected.push(label.to_string()),
                    Err(err) if idx == 0 => return Err(err),
                    Err(_) => {}
                }
            }
            let arc_path = root.join(arc_rel);
            if arc_path.is_file() {
                let _ = load_text_arc(&arc_path, &mut tags);
            }
        }

        if records.is_empty() {
            return Err(GdError::ValidationFailed(format!(
                "No Grim Dawn database (.arz) files found under {}",
                root.display()
            )));
        }

        on_progress(85, "Building mastery trees, devotions, and skill icons…");
        let built = build_database(Some(root.to_path_buf()), expansions_detected, &records, &tags)?;

        if let Some(ref path) = cache_file
            && let Some(parent) = path.parent()
        {
            on_progress(95, "Saving local cache for instant next startup…");
            let _ = std::fs::create_dir_all(parent);
            if let Ok(bytes) = serde_json::to_vec(&built) {
                let _ = crate::backup::atomic_write(path, &bytes);
            }
        }
        on_progress(100, "Ready");
        Ok(built)
    }

    pub fn mastery_by_index(&self, index: u32) -> Option<&MasteryDef> {
        self.masteries.iter().find(|m| m.index == index)
    }

    pub fn find_skill(&self, skill_id: &str) -> Option<(&MasteryDef, &SkillDef)> {
        let lower = normalize_record_path(skill_id);
        for mastery in &self.masteries {
            for skill in &mastery.skills {
                if skill.id == lower {
                    return Some((mastery, skill));
                }
            }
        }
        None
    }

    pub fn find_mastery_for_skill(&self, skill_id: &str) -> Option<&MasteryDef> {
        let lower = normalize_record_path(skill_id);
        self.masteries.iter().find(|m| {
            m.mastery_bar_skill_id == lower || m.skills.iter().any(|s| s.id == lower)
        })
    }

    pub fn class_tag_for_masteries(&self, indices: &[u32]) -> String {
        let mut sorted: Vec<u32> = indices.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        match sorted.as_slice() {
            [] => String::new(),
            [a] => format!("tagSkillClassName{:02}", a),
            [a, b, ..] => format!("tagSkillClassName{:02}{:02}", a, b),
        }
    }

    pub fn class_display_name(&self, indices: &[u32]) -> String {
        let tag = self.class_tag_for_masteries(indices);
        if tag.is_empty() {
            return "Classless".to_string();
        }
        self.class_names
            .get(&tag)
            .cloned()
            .unwrap_or(tag)
    }

    pub fn devotion_star_by_skill_id(&self, skill_id: &str) -> Option<(&ConstellationDef, &DevotionStarDef)> {
        let lower = normalize_record_path(skill_id);
        for c in &self.constellations {
            for s in &c.stars {
                if s.skill_id == lower {
                    return Some((c, s));
                }
            }
        }
        None
    }
}

pub fn normalize_record_path(path: &str) -> String {
    path.trim().replace('\\', "/").to_ascii_lowercase()
}

#[derive(Debug, Default)]
struct DbrRecord {
    fields: HashMap<String, Vec<String>>,
}

impl DbrRecord {
    fn first(&self, key: &str) -> Option<&str> {
        self.fields
            .get(key)
            .and_then(|v| v.first())
            .map(String::as_str)
    }

    fn all(&self, key: &str) -> &[String] {
        self.fields.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    fn first_u32(&self, key: &str) -> Option<u32> {
        self.first(key).and_then(|s| s.parse::<f64>().ok()).map(|f| f as u32)
    }

    fn first_i32(&self, key: &str) -> Option<i32> {
        self.first(key).and_then(|s| s.parse::<f64>().ok()).map(|f| f as i32)
    }
}

fn should_load_arz_record(name: &str) -> bool {
    let lower = name.to_ascii_lowercase().replace('\\', "/");
    lower == "records/creatures/pc/malepc01.dbr"
        || lower == "records/creatures/pc/playerlevels.dbr"
        || lower.starts_with("records/skills/playerclass")
        || lower.starts_with("records/skills/devotion/")
        || lower.starts_with("records/ui/skills/")
}

fn read_u16_le(data: &[u8], off: usize) -> Result<u16> {
    if off + 2 > data.len() {
        return Err(GdError::UnexpectedEof {
            offset: off,
            needed: 2,
        });
    }
    Ok(u16::from_le_bytes([data[off], data[off + 1]]))
}

fn read_u32_le(data: &[u8], off: usize) -> Result<u32> {
    if off + 4 > data.len() {
        return Err(GdError::UnexpectedEof {
            offset: off,
            needed: 4,
        });
    }
    Ok(u32::from_le_bytes([
        data[off],
        data[off + 1],
        data[off + 2],
        data[off + 3],
    ]))
}

fn load_arz_filtered(path: &Path, out: &mut HashMap<String, DbrRecord>) -> Result<()> {
    let data = std::fs::read(path)?;
    if data.len() < 24 {
        return Err(GdError::UnexpectedEof {
            offset: 0,
            needed: 24,
        });
    }
    let unknown = read_u16_le(&data, 0)?;
    let version = read_u16_le(&data, 2)?;
    if unknown != 2 || version != 3 {
        return Err(GdError::UnsupportedVersion {
            context: "ARZ archive",
            version: version as u32,
        });
    }
    let rec_start = read_u32_le(&data, 4)? as usize;
    let rec_num = read_u32_le(&data, 12)? as usize;
    let str_start = read_u32_le(&data, 16)? as usize;

    let mut pos = str_start;
    let str_count = read_u32_le(&data, pos)? as usize;
    pos += 4;
    let mut strings = Vec::with_capacity(str_count);
    for _ in 0..str_count {
        let len = read_u32_le(&data, pos)? as usize;
        pos += 4;
        if pos + len > data.len() {
            return Err(GdError::UnexpectedEof {
                offset: pos,
                needed: len,
            });
        }
        let s = String::from_utf8_lossy(&data[pos..pos + len]).into_owned();
        pos += len;
        strings.push(s);
    }

    let mut rpos = rec_start;
    for _ in 0..rec_num {
        let str_id = read_u32_le(&data, rpos)? as usize;
        rpos += 4;
        let type_len = read_u32_le(&data, rpos)? as usize;
        rpos += 4 + type_len;
        let data_offset = read_u32_le(&data, rpos)? as usize;
        let len_comp = read_u32_le(&data, rpos + 4)? as usize;
        let len_decomp = read_u32_le(&data, rpos + 8)? as usize;
        rpos += 12 + 8;

        let Some(rec_name_raw) = strings.get(str_id) else {
            continue;
        };
        if !should_load_arz_record(rec_name_raw) {
            continue;
        }
        let rec_name = normalize_record_path(rec_name_raw);
        let start = data_offset + 24;
        if start + len_comp > data.len() {
            continue;
        }
        let Ok(decompressed) = lz4_flex::block::decompress(&data[start..start + len_comp], len_decomp)
        else {
            continue;
        };

        let mut fields: HashMap<String, Vec<String>> = HashMap::new();
        let mut dpos = 0usize;
        while dpos + 8 <= decompressed.len() {
            let var_type = read_u16_le(&decompressed, dpos)?;
            let count = read_u16_le(&decompressed, dpos + 2)? as usize;
            let key_idx = read_u32_le(&decompressed, dpos + 4)? as usize;
            dpos += 8;
            if dpos + count * 4 > decompressed.len() {
                break;
            }
            let key = strings.get(key_idx).cloned().unwrap_or_default();
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                let raw = read_u32_le(&decompressed, dpos)?;
                dpos += 4;
                let val = match var_type {
                    0 => (raw as i32).to_string(),
                    1 => f32::from_bits(raw).to_string(),
                    2 => strings.get(raw as usize).cloned().unwrap_or_default(),
                    3 => {
                        if raw != 0 {
                            "1".to_string()
                        } else {
                            "0".to_string()
                        }
                    }
                    _ => raw.to_string(),
                };
                values.push(val);
            }
            fields.insert(key, values);
        }
        out.insert(rec_name, DbrRecord { fields });
    }
    Ok(())
}

fn load_text_arc(path: &Path, tags: &mut HashMap<String, String>) -> Result<()> {
    let data = std::fs::read(path)?;
    if data.len() < 28 {
        return Err(GdError::UnexpectedEof {
            offset: 0,
            needed: 28,
        });
    }
    let version = read_u32_le(&data, 4)?;
    if version != 3 {
        return Err(GdError::UnsupportedVersion {
            context: "ARC archive",
            version,
        });
    }
    let num_files = read_u32_le(&data, 8)? as usize;
    let num_parts = read_u32_le(&data, 12)? as usize;
    let size_records = read_u32_le(&data, 16)? as usize;
    let size_strings = read_u32_le(&data, 20)? as usize;
    let offset_records = read_u32_le(&data, 24)? as usize;

    let mut parts = Vec::with_capacity(num_parts);
    for i in 0..num_parts {
        let p = offset_records + i * 12;
        parts.push((
            read_u32_le(&data, p)? as usize,
            read_u32_le(&data, p + 4)? as usize,
            read_u32_le(&data, p + 8)? as usize,
        ));
    }

    let str_base = offset_records + size_records;
    let toc_base = str_base + size_strings;

    for i in 0..num_files {
        let t = toc_base + i * 44;
        if t + 44 > data.len() {
            break;
        }
        let entry_type = read_u32_le(&data, t)?;
        let entry_offset = read_u32_le(&data, t + 4)? as usize;
        let len_comp = read_u32_le(&data, t + 8)? as usize;
        let len_decomp = read_u32_le(&data, t + 12)? as usize;
        let part_count = read_u32_le(&data, t + 28)? as usize;
        let part_index = read_u32_le(&data, t + 32)? as usize;
        let len_str = read_u32_le(&data, t + 36)? as usize;
        let off_str = read_u32_le(&data, t + 40)? as usize;

        if str_base + off_str + len_str > data.len() {
            continue;
        }
        let filename = String::from_utf8_lossy(&data[str_base + off_str..str_base + off_str + len_str])
            .to_ascii_lowercase();
        if !filename.ends_with(".txt") {
            continue;
        }
        if !(filename.contains("skill")
            || filename.contains("ui")
            || filename.contains("constellation")
            || filename.contains("devotion")
            || filename.contains("class"))
        {
            continue;
        }

        let mut content = Vec::with_capacity(len_decomp);
        if entry_type == 1 && len_comp == len_decomp {
            if entry_offset + len_decomp <= data.len() {
                content.extend_from_slice(&data[entry_offset..entry_offset + len_decomp]);
            }
        } else {
            for p_idx in part_index..part_index.saturating_add(part_count) {
                let Some(&(p_off, p_comp, p_decomp)) = parts.get(p_idx) else {
                    break;
                };
                if p_off + p_comp > data.len() {
                    break;
                }
                if p_comp == p_decomp {
                    content.extend_from_slice(&data[p_off..p_off + p_decomp]);
                } else if let Ok(chunk) = lz4_flex::block::decompress(&data[p_off..p_off + p_comp], p_decomp) {
                    content.extend_from_slice(&chunk);
                }
            }
        }

        let text = String::from_utf8_lossy(&content);
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                tags.insert(k.trim().to_string(), clean_gd_tag_text(v.trim()));
            }
        }
    }
    Ok(())
}

fn clean_gd_tag_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' && chars.peek() == Some(&'^') {
            for inner in chars.by_ref() {
                if inner == '}' {
                    break;
                }
            }
        } else if c == '^' {
            let _ = chars.next();
        } else {
            out.push(c);
        }
    }
    out.replace("{^n}", "\n")
}

fn resolve_tag(tags: &HashMap<String, String>, tag: Option<&str>, fallback: &str) -> String {
    if let Some(t) = tag
        && let Some(val) = tags.get(t)
    {
        return val.clone();
    }
    tag.filter(|t| !t.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn build_database(
    game_dir: Option<PathBuf>,
    expansions_detected: Vec<String>,
    records: &HashMap<String, DbrRecord>,
    tags: &HashMap<String, String>,
) -> Result<GameDatabase> {
    let player_rec = records.get("records/creatures/pc/malepc01.dbr");
    let levels_rec = records.get("records/creatures/pc/playerlevels.dbr");

    let base_physique = player_rec
        .and_then(|r| r.first_u32("characterStrength"))
        .unwrap_or(50);
    let base_cunning = player_rec
        .and_then(|r| r.first_u32("characterDexterity"))
        .unwrap_or(50);
    let base_spirit = player_rec
        .and_then(|r| r.first_u32("characterIntelligence"))
        .unwrap_or(50);
    let attribute_points_per_click = levels_rec
        .and_then(|r| r.first_u32("characterStrengthIncrement"))
        .filter(|&v| v > 0)
        .unwrap_or(8);
    let max_devotion_points = levels_rec
        .and_then(|r| r.first_u32("maxDevotionPoints"))
        .unwrap_or(55);

    let mut mastery_tier_levels = vec![1, 5, 10, 15, 20, 25, 32, 40, 50];
    if let Some(lvl) = levels_rec {
        let mut parsed = Vec::new();
        for tier in 1..=9 {
            let key = format!("skillMasteryTierLevel{tier}");
            if let Some(req) = lvl.first_u32(&key) {
                parsed.push(req);
            }
        }
        if !parsed.is_empty() {
            mastery_tier_levels = parsed;
        }
    }

    let mut class_names = BTreeMap::new();
    for (k, v) in tags {
        if k.starts_with("tagSkillClassName") {
            class_names.insert(k.clone(), v.clone());
        }
    }

    let mut button_by_skill: HashMap<String, (i32, i32, bool, Option<String>, Option<String>)> =
        HashMap::new();
    let mut class_table_by_index: HashMap<u32, &DbrRecord> = HashMap::new();
    if let Some(master_table) = records.get("records/ui/skills/skills_mastertable.dbr") {
        for i in 1..=20 {
            let key = format!("skillCtrlPane{i}");
            if let Some(pane_path) = master_table.first(&key) {
                let norm = normalize_record_path(pane_path);
                if let Some(ct) = records.get(&norm) {
                    class_table_by_index.insert(i as u32, ct);
                    for btn_path in ct.all("tabSkillButtons") {
                        let bnorm = normalize_record_path(btn_path);
                        if let Some(btn) = records.get(&bnorm)
                            && let Some(sk) = btn.first("skillName")
                        {
                            let sx = btn.first_i32("bitmapPositionX").unwrap_or(0);
                            let sy = btn.first_i32("bitmapPositionY").unwrap_or(0);
                            let circ = btn.first("isCircular").is_some_and(|v| v == "1");
                            let b_up = btn
                                .first("bitmapNameUp")
                                .filter(|s| !s.is_empty())
                                .map(|s| crate::archive::normalize_tex_key(s, "ui/"));
                            let b_down = btn
                                .first("bitmapNameDown")
                                .filter(|s| !s.is_empty())
                                .map(|s| crate::archive::normalize_tex_key(s, "ui/"));
                            button_by_skill.insert(
                                normalize_record_path(sk),
                                (sx, sy, circ, b_up, b_down),
                            );
                        }
                    }
                }
            }
        }
    }

    let mut masteries = Vec::new();
    if let Some(player) = player_rec {
        for idx in 1..=20u32 {
            let tree_key = format!("skillTree{idx}");
            let Some(tree_path_raw) = player.first(&tree_key) else {
                continue;
            };
            let tree_id = normalize_record_path(tree_path_raw);
            let Some(tree_rec) = records.get(&tree_id) else {
                continue;
            };

            let title_tag = class_table_by_index
                .get(&idx)
                .and_then(|ct| ct.first("skillTabTitle"))
                .map(str::to_string)
                .unwrap_or_else(|| format!("tagSkillClassName{:02}", idx));
            let mastery_name = resolve_tag(tags, Some(&title_tag), &format!("Mastery {idx}"));

            let mut mastery_bar_skill_id = String::new();
            let mut max_mastery_level = 50u32;
            let mut skills: Vec<SkillDef> = Vec::new();
            let mut seen_skill_ids = std::collections::HashSet::new();
            let mut current_base_skill: Option<String> = None;

            for slot in 1..=60u32 {
                let sk_key = format!("skillName{slot}");
                let Some(sk_path_raw) = tree_rec.first(&sk_key) else {
                    continue;
                };
                let sk_id = normalize_record_path(sk_path_raw);
                if !seen_skill_ids.insert(sk_id.clone()) {
                    continue;
                }
                let Some(sk_rec) = records.get(&sk_id) else {
                    continue;
                };

                let template = sk_rec
                    .first("templateName")
                    .map(normalize_record_path)
                    .unwrap_or_default();
                let rec_class = sk_rec.first("Class").unwrap_or("");
                let is_mastery_bar = template.ends_with("skill_mastery.tpl")
                    || sk_id.contains("_classtraining_");

                let max_level = sk_rec.first_u32("skillMaxLevel").unwrap_or(if is_mastery_bar { 50 } else { 12 });
                let ultimate_level = sk_rec
                    .first_u32("skillUltimateLevel")
                    .unwrap_or(max_level);

                if is_mastery_bar {
                    mastery_bar_skill_id = sk_id.clone();
                    max_mastery_level = max_level;
                }

                let buff_rec = sk_rec
                    .first("buffSkillName")
                    .map(normalize_record_path)
                    .and_then(|p| records.get(&p));

                let tier = sk_rec
                    .first_u32("skillTier")
                    .filter(|&t| t > 0)
                    .or_else(|| buff_rec.and_then(|b| b.first_u32("skillTier")))
                    .unwrap_or(0);
                let required_mastery_points = if is_mastery_bar || tier == 0 {
                    0
                } else {
                    mastery_tier_levels
                        .get((tier - 1) as usize)
                        .copied()
                        .unwrap_or(0)
                };

                let display_tag = sk_rec
                    .first("skillDisplayName")
                    .filter(|s| !s.is_empty())
                    .or_else(|| buff_rec.and_then(|b| b.first("skillDisplayName")));
                let desc_tag = sk_rec
                    .first("skillBaseDescription")
                    .filter(|s| !s.is_empty())
                    .or_else(|| buff_rec.and_then(|b| b.first("skillBaseDescription")));

                let fallback_name = sk_id
                    .rsplit('/')
                    .next()
                    .unwrap_or(&sk_id)
                    .trim_end_matches(".dbr");
                let name = if is_mastery_bar {
                    format!("{mastery_name} Mastery")
                } else {
                    resolve_tag(tags, display_tag, fallback_name)
                };
                let description = resolve_tag(tags, desc_tag, "");

                let is_transmuter = rec_class.contains("Transmuter")
                    || template.contains("transmuter");
                let is_modifier = rec_class.contains("Modifier")
                    || template.contains("modifier");

                // Grim Dawn .dbr files spell the field "skillDependancy" (with an "a").
                let raw_deps = if !sk_rec.all("skillDependancy").is_empty() {
                    sk_rec.all("skillDependancy")
                } else if !sk_rec.all("skillDependency").is_empty() {
                    sk_rec.all("skillDependency")
                } else {
                    buff_rec
                        .map(|b| b.all("skillDependancy"))
                        .unwrap_or(&[])
                };
                let mut dependencies: Vec<String> = raw_deps
                    .iter()
                    .filter(|s| !s.is_empty())
                    .map(|s| normalize_record_path(s))
                    .collect();
                let dependency_all = sk_rec
                    .first("skillDependancyAll")
                    .or_else(|| buff_rec.and_then(|b| b.first("skillDependancyAll")))
                    .is_some_and(|v| v == "1");

                // In Grim Dawn's SkillTree layout, modifiers and transmuters implicitly require
                // the immediately preceding base skill in _classtree_classXX.dbr.
                if !is_mastery_bar {
                    if is_modifier || is_transmuter {
                        if dependencies.is_empty()
                            && let Some(ref base_id) = current_base_skill
                        {
                            dependencies.push(base_id.clone());
                        }
                    } else {
                        current_base_skill = Some(sk_id.clone());
                    }
                }

                let (pos_x, pos_y, is_circular, btn_up, btn_down) = button_by_skill
                    .get(&sk_id)
                    .cloned()
                    .unwrap_or((0, 0, false, None, None));

                let icon_up = sk_rec
                    .first("skillUpBitmapName")
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        buff_rec
                            .and_then(|b| b.first("skillUpBitmapName"))
                            .filter(|s| !s.is_empty())
                    })
                    .map(|s| crate::archive::normalize_tex_key(s, "ui/"))
                    .or(btn_up);
                let icon_down = sk_rec
                    .first("skillDownBitmapName")
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        buff_rec
                            .and_then(|b| b.first("skillDownBitmapName"))
                            .filter(|s| !s.is_empty())
                    })
                    .map(|s| crate::archive::normalize_tex_key(s, "ui/"))
                    .or(btn_down);

                skills.push(SkillDef {
                    id: sk_id,
                    name,
                    description,
                    mastery_index: idx,
                    is_mastery_bar,
                    is_transmuter,
                    is_modifier,
                    tier,
                    required_mastery_points,
                    max_level,
                    ultimate_level,
                    dependencies,
                    dependency_all,
                    connector_from: None,
                    pos_x,
                    pos_y,
                    is_circular,
                    icon_up,
                    icon_down,
                });
            }

            // Compute visual tree connectors: chain same-row modifiers left-to-right from their base skill,
            // and branch off-row transmuters/modifiers from the nearest left-side node on the base row.
            let mut by_base: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, s) in skills.iter().enumerate() {
                if (s.is_modifier || s.is_transmuter)
                    && let Some(base_id) = s.dependencies.first()
                {
                    by_base.entry(base_id.clone()).or_default().push(i);
                }
            }
            for (base_id, children) in by_base {
                let Some(base_idx) = skills.iter().position(|s| s.id == base_id) else {
                    continue;
                };
                let base_y = skills[base_idx].pos_y;
                let mut same_row: Vec<usize> = children
                    .iter()
                    .copied()
                    .filter(|&i| (skills[i].pos_y - base_y).abs() <= 12)
                    .collect();
                same_row.sort_by_key(|&i| skills[i].pos_x);

                let mut prev = base_id.clone();
                let mut main_chain: Vec<(i32, String)> = vec![(skills[base_idx].pos_x, base_id.clone())];
                for &child_idx in &same_row {
                    skills[child_idx].connector_from = Some(prev.clone());
                    prev = skills[child_idx].id.clone();
                    main_chain.push((skills[child_idx].pos_x, prev.clone()));
                }

                for &child_idx in &children {
                    if skills[child_idx].connector_from.is_some() {
                        continue;
                    }
                    let cx = skills[child_idx].pos_x;
                    let anchor = main_chain
                        .iter()
                        .filter(|(mx, _)| *mx < cx)
                        .max_by_key(|(mx, _)| *mx)
                        .map(|(_, id)| id.clone())
                        .unwrap_or_else(|| base_id.clone());
                    skills[child_idx].connector_from = Some(anchor);
                }
            }

            if !mastery_bar_skill_id.is_empty() {
                masteries.push(MasteryDef {
                    index: idx,
                    tree_id,
                    name: mastery_name,
                    mastery_bar_skill_id,
                    max_mastery_level,
                    icon: None,
                    portrait: None,
                    skills,
                });
            }
        }
    }

    let mut constellations = Vec::new();
    let mut constellation_paths: Vec<&String> = records
        .iter()
        .filter_map(|(k, rec)| {
            let tpl = rec.first("templateName").map(normalize_record_path)?;
            if tpl == "database/templates/ingameui/devotionconstellation.tpl" {
                Some(k)
            } else {
                None
            }
        })
        .collect();
    constellation_paths.sort();

    for c_path in constellation_paths {
        let Some(rec) = records.get(c_path) else {
            continue;
        };
        let fallback_name = c_path
            .rsplit('/')
            .next()
            .unwrap_or(c_path)
            .trim_end_matches(".dbr");
        let name = resolve_tag(tags, rec.first("constellationDisplayTag"), fallback_name);
        let description = resolve_tag(tags, rec.first("constellationInfoTag"), "");

        let mut required_affinities = BTreeMap::new();
        let mut granted_affinities = BTreeMap::new();
        for i in 1..=6 {
            if let Some(aff_name) = rec.first(&format!("affinityRequiredName{i}"))
                && let Some(pts) = rec.first_u32(&format!("affinityRequired{i}"))
                && !aff_name.is_empty()
                && pts > 0
            {
                *required_affinities.entry(aff_name.to_string()).or_insert(0) += pts;
            }
            if let Some(aff_name) = rec.first(&format!("affinityGivenName{i}"))
                && let Some(pts) = rec.first_u32(&format!("affinityGiven{i}"))
                && !aff_name.is_empty()
                && pts > 0
            {
                *granted_affinities.entry(aff_name.to_string()).or_insert(0) += pts;
            }
        }

        let mut stars = Vec::new();
        for i in 1..=12u32 {
            let Some(btn_path) = rec.first(&format!("devotionButton{i}")) else {
                continue;
            };
            if btn_path.is_empty() {
                continue;
            }
            let bnorm = normalize_record_path(btn_path);
            let Some(btn_rec) = records.get(&bnorm) else {
                continue;
            };
            let Some(sk_raw) = btn_rec.first("skillName") else {
                continue;
            };
            let sk_id = normalize_record_path(sk_raw);
            let sk_rec = records.get(&sk_id);
            let s_name = resolve_tag(
                tags,
                sk_rec.and_then(|s| s.first("skillDisplayName")),
                &format!("{name} Star {i}"),
            );
            let s_desc = resolve_tag(
                tags,
                sk_rec.and_then(|s| s.first("skillBaseDescription")),
                "",
            );
            let has_celestial_power = sk_rec
                .and_then(|s| s.first("autoCastSkill"))
                .is_some_and(|v| !v.is_empty())
                || sk_rec
                    .and_then(|s| s.first("skillMaxLevel"))
                    .is_some_and(|v| v.parse::<u32>().unwrap_or(1) > 1);
            stars.push(DevotionStarDef {
                index: i,
                skill_id: sk_id,
                name: s_name,
                description: s_desc,
                pos_x: btn_rec.first_i32("bitmapPositionX").unwrap_or(0),
                pos_y: btn_rec.first_i32("bitmapPositionY").unwrap_or(0),
                has_celestial_power,
            });
        }

        if !stars.is_empty() {
            constellations.push(ConstellationDef {
                id: c_path.clone(),
                name,
                description,
                required_affinities,
                granted_affinities,
                stars,
            });
        }
    }

    if let Some(ref root) = game_dir {
        let mut wanted = std::collections::HashSet::new();
        for m in &masteries {
            for s in &m.skills {
                if let Some(ref k) = s.icon_up {
                    wanted.insert(k.clone());
                }
                if let Some(ref k) = s.icon_down {
                    wanted.insert(k.clone());
                }
            }
        }
        let ui_arcs = [
            "resources/UI.arc",
            "gdx1/resources/UI.arc",
            "gdx2/resources/UI.arc",
            "gdx3/resources/UI.arc",
        ];
        let icons = crate::archive::load_tex_icons_as_data_urls(root, &ui_arcs, &wanted);
        let portrait_keys: std::collections::HashSet<String> = masteries
            .iter()
            .map(|m| format!("skills/skillallocation/skills_classimage{:02}.tex", m.index))
            .collect();
        let portraits = crate::archive::load_tex_cropped_thumbnails_as_data_urls(
            root,
            &ui_arcs,
            &portrait_keys,
            0,
            35,
            265,
            72,
        );
        let full_art_keys: std::collections::HashSet<String> = masteries
            .iter()
            .map(|m| format!("skills/classselection/skills_classselectedimage{:02}.tex", m.index))
            .collect();
        let full_arts = crate::archive::load_tex_resized_as_data_urls(
            root,
            &ui_arcs,
            &full_art_keys,
            280,
            200,
        );
        for m in &mut masteries {
            let pkey = format!("skills/skillallocation/skills_classimage{:02}.tex", m.index);
            let akey = format!("skills/classselection/skills_classselectedimage{:02}.tex", m.index);
            m.icon = portraits.get(&pkey).cloned();
            m.portrait = full_arts.get(&akey).cloned();
            for s in &mut m.skills {
                s.icon_up = s.icon_up.as_ref().and_then(|k| icons.get(k).cloned());
                s.icon_down = s.icon_down.as_ref().and_then(|k| icons.get(k).cloned());
            }
        }
    }

    constellations.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(GameDatabase {
        game_dir,
        expansions_detected,
        base_physique,
        base_cunning,
        base_spirit,
        attribute_points_per_click,
        max_devotion_points,
        mastery_tier_levels,
        masteries,
        class_names,
        constellations,
    })
}
