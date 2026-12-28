use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::archive::{ITEM_ARC_LAYERS, load_tex_icons_as_data_urls};
use crate::gamedata::{GameDatabase, normalize_record_path};
use crate::reference::{ReferenceDatabase, StatBlock};
use crate::respec::RespecDraft;
use crate::save::CharacterSave;
use crate::save::items::EquippedItem;

pub const EQUIP_SLOT_NAMES: [&str; 14] = [
    "Head",
    "Amulet",
    "Chest",
    "Legs",
    "Feet",
    "Hands",
    "Ring Right",
    "Ring Left",
    "Waist",
    "Shoulders",
    "Medal",
    "Relic",
    "Main Hand",
    "Off Hand",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Normal,
    Elite,
    Ultimate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildInput {
    pub level: u32,
    pub difficulty: Difficulty,
    pub draft: RespecDraft,
    pub equipped_items: BTreeMap<String, String>,
    #[serde(default)]
    pub slot_components: BTreeMap<String, String>,
    #[serde(default)]
    pub slot_augments: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildSlotSummary {
    pub item_id: String,
    pub name: String,
    pub rarity: String,
    pub level_req: u32,
    pub armor: u32,
    pub component_id: Option<String>,
    pub component_name: Option<String>,
    pub augment_id: Option<String>,
    pub augment_name: Option<String>,
    pub icon_data_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResistanceSummary {
    pub name: String,
    pub effective: i32,
    pub uncapped: i32,
    pub cap: i32,
    pub overcap: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveSkillRank {
    pub skill_id: String,
    pub skill_name: String,
    pub mastery_name: String,
    pub invested: u32,
    pub bonus: u32,
    pub effective: u32,
    pub max_level: u32,
    pub ultimate_level: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalculatedBuild {
    pub class_name: String,
    pub level: u32,
    pub difficulty: Difficulty,
    pub physique: i32,
    pub cunning: i32,
    pub spirit: i32,
    pub health: i32,
    pub energy: i32,
    pub offensive_ability: i32,
    pub defensive_ability: i32,
    pub total_armor: u32,
    pub attack_speed_pct: f32,
    pub cast_speed_pct: f32,
    pub run_speed_pct: f32,
    pub crit_damage_pct: f32,
    pub resistances: Vec<ResistanceSummary>,
    pub damage_bonuses_pct: BTreeMap<String, f32>,
    pub effective_skills: Vec<EffectiveSkillRank>,
    pub pet_bonuses: BTreeMap<String, f32>,
    pub unsupported_modifiers: Vec<String>,
    #[serde(default)]
    pub equipped_summaries: BTreeMap<String, BuildSlotSummary>,
}

impl BuildInput {
    pub fn from_character(save: &CharacterSave, db: &GameDatabase) -> Self {
        let draft = RespecDraft::from_character(save, db);
        let mut equipped_items = BTreeMap::new();
        let mut slot_components = BTreeMap::new();
        let mut slot_augments = BTreeMap::new();
        let mut record_slot = |slot_name: &str, item: &EquippedItem| {
            if item.base.item_id.is_empty() {
                return;
            }
            equipped_items.insert(
                slot_name.to_string(),
                normalize_record_path(&item.base.item_id),
            );
            if !item.base.relic_id.is_empty() {
                slot_components.insert(
                    slot_name.to_string(),
                    normalize_record_path(&item.base.relic_id),
                );
            }
            if !item.base.enchantment_id.is_empty() {
                slot_augments.insert(
                    slot_name.to_string(),
                    normalize_record_path(&item.base.enchantment_id),
                );
            }
        };
        if let Some(eq) = &save.inventory.equipment {
            for (idx, slot_name) in EQUIP_SLOT_NAMES[..12].iter().enumerate() {
                if let Some(item) = eq.equipment.get(idx) {
                    record_slot(slot_name, item);
                }
            }
            let weapons = if eq.use_alternate != 0 {
                &eq.weapon2
            } else {
                &eq.weapon1
            };
            if let Some(main_hand) = weapons.first() {
                record_slot("Main Hand", main_hand);
            }
            if let Some(off_hand) = weapons.get(1) {
                record_slot("Off Hand", off_hand);
            }
        }

        let difficulty = match save.info.difficulty {
            1 => Difficulty::Elite,
            2 => Difficulty::Ultimate,
            _ => Difficulty::Normal,
        };

        Self {
            level: save.header.level,
            difficulty,
            draft,
            equipped_items,
            slot_components,
            slot_augments,
        }
    }
}

pub fn calculate_build(
    input: &BuildInput,
    game_db: &GameDatabase,
    ref_db: &ReferenceDatabase,
) -> CalculatedBuild {
    calculate_build_with_icons(input, game_db, ref_db, None)
}

pub fn calculate_build_with_icons(
    input: &BuildInput,
    game_db: &GameDatabase,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> CalculatedBuild {
    let step = game_db.attribute_points_per_click as i32;
    let mut physique = game_db.base_physique as i32 + input.draft.physique_points as i32 * step;
    let mut cunning = game_db.base_cunning as i32 + input.draft.cunning_points as i32 * step;
    let mut spirit = game_db.base_spirit as i32 + input.draft.spirit_points as i32 * step;

    let mut flat_health = 250 + (input.level as i32 * 25);
    let mut health_pct = 0.0f32;
    let mut flat_energy = 250 + (input.level as i32 * 10);
    let mut flat_oa = 0i32;
    let mut flat_da = 0i32;
    let mut total_armor = 0u32;
    let mut attack_speed_pct = 100.0f32;
    let mut cast_speed_pct = 100.0f32;
    let mut run_speed_pct = 100.0f32;
    let mut crit_damage_pct = 0.0f32;

    let mut raw_resists: BTreeMap<String, i32> = BTreeMap::new();
    let mut max_resist_bonus: BTreeMap<String, i32> = BTreeMap::new();
    let mut damage_bonuses_pct: BTreeMap<String, f32> = BTreeMap::new();
    let mut pet_bonuses: BTreeMap<String, f32> = BTreeMap::new();
    let mut unsupported_set: BTreeSet<String> = BTreeSet::new();

    let mut plus_all_skills = 0u32;
    let mut plus_mastery: BTreeMap<String, u32> = BTreeMap::new();
    let mut plus_skill: BTreeMap<String, u32> = BTreeMap::new();

    // Mastery bar contribution (approx. baseline per point across masteries).
    for &m_idx in &input.draft.selected_masteries {
        if let Some(m) = game_db.mastery_by_index(m_idx) {
            let bar = input
                .draft
                .skill_ranks
                .get(&m.mastery_bar_skill_id)
                .copied()
                .unwrap_or(0) as i32;
            physique += bar * 3;
            cunning += bar * 3;
            spirit += bar * 3;
            flat_health += bar * 20;
            flat_energy += bar * 12;
        }
    }

    let mut apply_stat_block = |label: &str, st: &StatBlock| {
        total_armor += st.armor;
        physique += st.physique;
        cunning += st.cunning;
        spirit += st.spirit;
        flat_health += st.health;
        health_pct += st.health_pct;
        flat_energy += st.energy;
        flat_oa += st.offensive_ability;
        flat_da += st.defensive_ability;
        attack_speed_pct += st.attack_speed_pct;
        cast_speed_pct += st.cast_speed_pct;
        run_speed_pct += st.run_speed_pct;
        crit_damage_pct += st.crit_damage_pct;
        plus_all_skills += st.plus_all_skills;

        for (k, &v) in &st.resistances {
            if k == "Elemental" {
                for elem in ["Fire", "Cold", "Lightning"] {
                    *raw_resists.entry(elem.to_string()).or_insert(0) += v;
                }
            } else {
                *raw_resists.entry(k.clone()).or_insert(0) += v;
            }
        }
        for (k, &v) in &st.max_resistances {
            *max_resist_bonus.entry(k.clone()).or_insert(0) += v;
        }
        for (k, &v) in &st.damage_bonuses_pct {
            *damage_bonuses_pct.entry(k.clone()).or_insert(0.0) += v;
        }
        for (k, &v) in &st.pet_bonuses {
            *pet_bonuses.entry(k.clone()).or_insert(0.0) += v;
        }
        for (k, &v) in &st.plus_mastery_skills {
            *plus_mastery.entry(k.clone()).or_insert(0) += v;
        }
        for (k, &v) in &st.plus_skills {
            *plus_skill.entry(k.clone()).or_insert(0) += v;
        }
        for u in &st.unsupported_modifiers {
            unsupported_set.insert(format!("{label}: {u}"));
        }
    };

    let mut wanted_bitmaps = HashSet::new();
    for item_id in input.equipped_items.values() {
        if let Some(item) = ref_db.find_item(item_id)
            && let Some(ref bmp) = item.bitmap_path
        {
            wanted_bitmaps.insert(bmp.clone());
        }
    }
    let icon_map = game_dir
        .map(|d| load_tex_icons_as_data_urls(d, &ITEM_ARC_LAYERS, &wanted_bitmaps))
        .unwrap_or_default();

    let mut equipped_summaries = BTreeMap::new();
    let mut missing_notes = Vec::new();
    for (slot, item_id) in &input.equipped_items {
        let Some(item) = ref_db.find_item(item_id) else {
            missing_notes.push(format!(
                "Equipped item in {slot} not found in local Item DB ({item_id})"
            ));
            continue;
        };
        apply_stat_block(&item.name, &item.stats);

        let comp_entry = input
            .slot_components
            .get(slot)
            .and_then(|cid| ref_db.find_item(cid));
        if let Some(c) = comp_entry {
            apply_stat_block(&c.name, &c.stats);
        }

        let aug_entry = input
            .slot_augments
            .get(slot)
            .and_then(|aid| ref_db.find_item(aid));
        if let Some(a) = aug_entry {
            apply_stat_block(&a.name, &a.stats);
        }

        let icon_data_url = item
            .bitmap_path
            .as_ref()
            .and_then(|bmp| icon_map.get(bmp).cloned());
        equipped_summaries.insert(
            slot.clone(),
            BuildSlotSummary {
                item_id: item.id.clone(),
                name: item.name.clone(),
                rarity: item.rarity.clone(),
                level_req: item.level_req,
                armor: item.stats.armor,
                component_id: comp_entry.map(|c| c.id.clone()),
                component_name: comp_entry.map(|c| c.name.clone()),
                augment_id: aug_entry.map(|a| a.id.clone()),
                augment_name: aug_entry.map(|a| a.name.clone()),
                icon_data_url,
            },
        );
    }
    drop(apply_stat_block);
    unsupported_set.extend(missing_notes);

    let cunning_dmg = (cunning as f32 * 0.416).round();
    if cunning_dmg > 0.0 {
        for k in ["Physical", "Pierce", "Bleeding"] {
            *damage_bonuses_pct.entry(k.to_string()).or_insert(0.0) += cunning_dmg;
        }
    }
    let spirit_dmg = (spirit as f32 * 0.47).round();
    if spirit_dmg > 0.0 {
        for k in ["Fire", "Cold", "Lightning", "Acid", "Vitality", "Aether", "Chaos"] {
            *damage_bonuses_pct.entry(k.to_string()).or_insert(0.0) += spirit_dmg;
        }
    }

    if !input.draft.devotion_stars.is_empty() {
        unsupported_set.insert(
            "Individual devotion star stat lines are not yet folded into sheet totals (mastery + gear + attributes are modeled).".to_string(),
        );
    }

    // Standard Grim Dawn attribute-derived secondary stats (0.5 OA per Cunning, 0.5 DA per Physique, 2.5 HP per Physique, 2 Energy per Spirit).
    let derived_health = ((flat_health as f32 + physique as f32 * 2.5) * (1.0 + health_pct / 100.0)).round() as i32;
    let derived_energy = flat_energy + spirit * 2;
    let offensive_ability = (cunning as f32 * 0.5).round() as i32 + flat_oa + (input.level as i32 * 12);
    let defensive_ability = (physique as f32 * 0.5).round() as i32 + flat_da + (input.level as i32 * 12);

    let (top_pen, bot_pen) = match input.difficulty {
        Difficulty::Normal => (0, 0),
        Difficulty::Elite => (-25, 0),
        Difficulty::Ultimate => (-50, -25),
    };
    let all_max_bonus = max_resist_bonus.get("All").copied().unwrap_or(0);

    let resist_defs: [(&str, i32, bool); 11] = [
        ("Fire", top_pen, false),
        ("Cold", top_pen, false),
        ("Lightning", top_pen, false),
        ("Poison & Acid", top_pen, false),
        ("Pierce", top_pen, false),
        ("Bleeding", bot_pen, false),
        ("Vitality", bot_pen, false),
        ("Aether", bot_pen, false),
        ("Chaos", bot_pen, false),
        ("Physical", 0, true),
        ("Stun", 0, false),
    ];

    let resistances = resist_defs
        .into_iter()
        .map(|(name, penalty, is_phys)| {
            let uncapped = raw_resists.get(name).copied().unwrap_or(0) + penalty;
            let cap = if is_phys {
                80
            } else {
                80 + all_max_bonus + max_resist_bonus.get(name).copied().unwrap_or(0)
            };
            let effective = uncapped.min(cap);
            let overcap = (uncapped - cap).max(0);
            ResistanceSummary {
                name: name.to_string(),
                effective,
                uncapped,
                cap,
                overcap,
            }
        })
        .collect();

    let mut effective_skills = Vec::new();
    for (skill_id, &invested) in &input.draft.skill_ranks {
        if invested == 0 {
            continue;
        }
        let Some((mastery, skill)) = game_db.find_skill(skill_id) else {
            continue;
        };
        if skill.is_mastery_bar {
            continue;
        }
        let mastery_bonus = plus_mastery.get(&mastery.tree_id).copied().unwrap_or(0);
        let specific_bonus = plus_skill.get(&skill.id).copied().unwrap_or(0);
        let bonus = plus_all_skills + mastery_bonus + specific_bonus;
        let effective = (invested + bonus).min(skill.ultimate_level);
        effective_skills.push(EffectiveSkillRank {
            skill_id: skill.id.clone(),
            skill_name: skill.name.clone(),
            mastery_name: mastery.name.clone(),
            invested,
            bonus,
            effective,
            max_level: skill.max_level,
            ultimate_level: skill.ultimate_level,
        });
    }
    effective_skills.sort_by(|a, b| {
        a.mastery_name
            .cmp(&b.mastery_name)
            .then_with(|| a.skill_name.cmp(&b.skill_name))
    });

    CalculatedBuild {
        class_name: game_db.class_display_name(&input.draft.selected_masteries),
        level: input.level,
        difficulty: input.difficulty,
        physique,
        cunning,
        spirit,
        health: derived_health,
        energy: derived_energy,
        offensive_ability,
        defensive_ability,
        total_armor,
        attack_speed_pct,
        cast_speed_pct,
        run_speed_pct,
        crit_damage_pct,
        resistances,
        damage_bonuses_pct,
        effective_skills,
        pet_bonuses,
        unsupported_modifiers: unsupported_set.into_iter().collect(),
        equipped_summaries,
    }
}

pub const BUILD_SHARE_PREFIX: &str = "GDT1:";
const MAX_DECOMPRESSED_BUILD_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedBuild {
    pub title: String,
    pub input: BuildInput,
}

#[derive(Debug, Serialize, Deserialize)]
struct CompactBuildV1 {
    t: String,
    l: u32,
    d: u8,
    m: Vec<u32>,
    a: [u32; 3],
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    s: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    v: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    e: BTreeMap<u8, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    c: BTreeMap<u8, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    g: BTreeMap<u8, String>,
}

fn shorten_dbr(path: &str, expected_prefix: &str) -> String {
    let norm = normalize_record_path(path);
    let no_ext = norm.strip_suffix(".dbr").unwrap_or(&norm);
    if let Some(rest) = no_ext.strip_prefix(expected_prefix) {
        rest.to_string()
    } else {
        format!("!{norm}")
    }
}

fn expand_dbr(short: &str, expected_prefix: &str) -> String {
    if let Some(raw) = short.strip_prefix('!') {
        normalize_record_path(raw)
    } else {
        format!("{expected_prefix}{short}.dbr")
    }
}

fn slot_to_index(slot: &str) -> Option<u8> {
    EQUIP_SLOT_NAMES
        .iter()
        .position(|&s| s == slot)
        .map(|i| i as u8)
}

pub fn encode_build_share_code(shared: &SharedBuild) -> crate::error::Result<String> {
    use base64::Engine;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Write;

    let d = match shared.input.difficulty {
        Difficulty::Normal => 0,
        Difficulty::Elite => 1,
        Difficulty::Ultimate => 2,
    };
    let s: BTreeMap<String, u32> = shared
        .input
        .draft
        .skill_ranks
        .iter()
        .filter(|(_, r)| **r > 0)
        .map(|(k, &v)| (shorten_dbr(k, "records/skills/"), v))
        .collect();
    let v: Vec<String> = shared
        .input
        .draft
        .devotion_stars
        .iter()
        .map(|id| shorten_dbr(id, "records/skills/devotion/"))
        .collect();

    let mut e = BTreeMap::new();
    for (slot, id) in &shared.input.equipped_items {
        if let Some(idx) = slot_to_index(slot)
            && !id.is_empty()
        {
            e.insert(idx, shorten_dbr(id, "records/items/"));
        }
    }
    let mut c = BTreeMap::new();
    for (slot, id) in &shared.input.slot_components {
        if let Some(idx) = slot_to_index(slot)
            && !id.is_empty()
        {
            c.insert(idx, shorten_dbr(id, "records/items/"));
        }
    }
    let mut g = BTreeMap::new();
    for (slot, id) in &shared.input.slot_augments {
        if let Some(idx) = slot_to_index(slot)
            && !id.is_empty()
        {
            g.insert(idx, shorten_dbr(id, "records/items/"));
        }
    }

    let compact = CompactBuildV1 {
        t: shared.title.trim().chars().take(80).collect(),
        l: shared.input.level.clamp(1, 100),
        d,
        m: shared.input.draft.selected_masteries.clone(),
        a: [
            shared.input.draft.physique_points,
            shared.input.draft.cunning_points,
            shared.input.draft.spirit_points,
        ],
        s,
        v,
        e,
        c,
        g,
    };

    let json = serde_json::to_vec(&compact)
        .map_err(|err| crate::error::GdError::ValidationFailed(err.to_string()))?;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&json)?;
    let compressed = encoder.finish()?;
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&compressed);
    Ok(format!("{BUILD_SHARE_PREFIX}{b64}"))
}

pub fn decode_build_share_code(raw: &str) -> crate::error::Result<SharedBuild> {
    use base64::Engine;
    use flate2::read::ZlibDecoder;
    use std::io::Read;

    let cleaned: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let payload = cleaned
        .strip_prefix(BUILD_SHARE_PREFIX)
        .ok_or_else(|| {
            crate::error::GdError::ValidationFailed(
                "Invalid build code: expected a code starting with 'GDT1:'.".to_string(),
            )
        })?;
    let trimmed_pad = payload.trim_end_matches('=');
    let compressed = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(trimmed_pad)
        .map_err(|_| {
            crate::error::GdError::ValidationFailed(
                "Invalid or truncated build code (base64 decode failed).".to_string(),
            )
        })?;

    let mut decoder = ZlibDecoder::new(compressed.as_slice());
    let mut json = Vec::new();
    decoder
        .by_ref()
        .take((MAX_DECOMPRESSED_BUILD_BYTES + 1) as u64)
        .read_to_end(&mut json)
        .map_err(|_| {
            crate::error::GdError::ValidationFailed(
                "Invalid or corrupted build code (checksum/decompression failed).".to_string(),
            )
        })?;
    if json.len() > MAX_DECOMPRESSED_BUILD_BYTES {
        return Err(crate::error::GdError::ValidationFailed(
            "Build code exceeds maximum allowed size.".to_string(),
        ));
    }

    let compact: CompactBuildV1 = serde_json::from_slice(&json).map_err(|_| {
        crate::error::GdError::ValidationFailed("Malformed build code payload.".to_string())
    })?;

    let difficulty = match compact.d {
        0 => Difficulty::Normal,
        1 => Difficulty::Elite,
        _ => Difficulty::Ultimate,
    };
    let skill_ranks: BTreeMap<String, u32> = compact
        .s
        .into_iter()
        .filter(|(_, r)| *r > 0)
        .map(|(k, r)| (expand_dbr(&k, "records/skills/"), r))
        .collect();
    let devotion_stars: BTreeSet<String> = compact
        .v
        .into_iter()
        .map(|id| expand_dbr(&id, "records/skills/devotion/"))
        .collect();

    let mut equipped_items = BTreeMap::new();
    for (idx, short) in compact.e {
        if let Some(&slot) = EQUIP_SLOT_NAMES.get(idx as usize) {
            equipped_items.insert(slot.to_string(), expand_dbr(&short, "records/items/"));
        }
    }
    let mut slot_components = BTreeMap::new();
    for (idx, short) in compact.c {
        if let Some(&slot) = EQUIP_SLOT_NAMES.get(idx as usize) {
            slot_components.insert(slot.to_string(), expand_dbr(&short, "records/items/"));
        }
    }
    let mut slot_augments = BTreeMap::new();
    for (idx, short) in compact.g {
        if let Some(&slot) = EQUIP_SLOT_NAMES.get(idx as usize) {
            slot_augments.insert(slot.to_string(), expand_dbr(&short, "records/items/"));
        }
    }

    let mut selected_masteries = compact.m;
    selected_masteries.sort_unstable();
    selected_masteries.dedup();

    Ok(SharedBuild {
        title: if compact.t.trim().is_empty() {
            "Imported Build".to_string()
        } else {
            compact.t
        },
        input: BuildInput {
            level: compact.l.clamp(1, 100),
            difficulty,
            draft: RespecDraft {
                selected_masteries,
                skill_ranks,
                devotion_stars,
                physique_points: compact.a[0],
                cunning_points: compact.a[1],
                spirit_points: compact.a[2],
            },
            equipped_items,
            slot_components,
            slot_augments,
        },
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquippedSlotView {
    pub slot: String,
    pub weapon_set: Option<u8>,
    pub item_id: Option<String>,
    pub display_name: Option<String>,
    pub base_name: Option<String>,
    pub prefix_name: Option<String>,
    pub suffix_name: Option<String>,
    pub component_name: Option<String>,
    pub augment_name: Option<String>,
    pub transmute_id: Option<String>,
    pub transmute_name: Option<String>,
    pub rarity: Option<String>,
    pub level_req: u32,
    pub armor: u32,
    pub set_name: Option<String>,
    pub icon_data_url: Option<String>,
    pub stats: Option<StatBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterEquipmentOverview {
    pub name: String,
    pub class_name: String,
    pub level: u32,
    pub hardcore: bool,
    pub difficulty: Difficulty,
    pub money: u32,
    pub tributes: u32,
    pub play_time_seconds: u32,
    pub deaths: u32,
    pub kills: u32,
    pub total_armor: u32,
    pub physique: i32,
    pub cunning: i32,
    pub spirit: i32,
    pub health: i32,
    pub energy: i32,
    pub use_alternate_weapons: bool,
    pub slots: Vec<EquippedSlotView>,
}

pub fn build_character_equipment_overview(
    save: &CharacterSave,
    game_db: &GameDatabase,
    ref_db: &ReferenceDatabase,
    game_dir: Option<&Path>,
) -> CharacterEquipmentOverview {
    let mut raw_slots: Vec<(&str, Option<u8>, Option<&EquippedItem>)> = Vec::with_capacity(16);
    let armor_labels = [
        "Head",
        "Amulet",
        "Chest",
        "Legs",
        "Feet",
        "Hands",
        "Ring Right",
        "Ring Left",
        "Waist",
        "Shoulders",
        "Medal",
        "Relic",
    ];
    let use_alternate_weapons = save
        .inventory
        .equipment
        .as_ref()
        .is_some_and(|e| e.use_alternate != 0);

    if let Some(eq) = &save.inventory.equipment {
        for (idx, label) in armor_labels.iter().enumerate() {
            raw_slots.push((*label, None, eq.equipment.get(idx)));
        }
        raw_slots.push(("Weapon 1 Main", Some(1), eq.weapon1.first()));
        raw_slots.push(("Weapon 1 Off", Some(1), eq.weapon1.get(1)));
        raw_slots.push(("Weapon 2 Main", Some(2), eq.weapon2.first()));
        raw_slots.push(("Weapon 2 Off", Some(2), eq.weapon2.get(1)));
    } else {
        for label in armor_labels {
            raw_slots.push((label, None, None));
        }
        raw_slots.push(("Weapon 1 Main", Some(1), None));
        raw_slots.push(("Weapon 1 Off", Some(1), None));
        raw_slots.push(("Weapon 2 Main", Some(2), None));
        raw_slots.push(("Weapon 2 Off", Some(2), None));
    }

    let mut wanted_bitmaps = HashSet::new();
    for (_, _, maybe_item) in &raw_slots {
        if let Some(eq) = maybe_item
            && !eq.base.item_id.is_empty()
            && let Some(entry) = ref_db.find_item(&eq.base.item_id)
            && let Some(ref bmp) = entry.bitmap_path
        {
            wanted_bitmaps.insert(bmp.clone());
        }
    }
    let icon_map = game_dir
        .map(|dir| load_tex_icons_as_data_urls(dir, &ITEM_ARC_LAYERS, &wanted_bitmaps))
        .unwrap_or_default();

    let mut total_armor = 0u32;
    let mut slots = Vec::with_capacity(raw_slots.len());
    for (label, weapon_set, maybe_item) in raw_slots {
        let Some(eq) = maybe_item.filter(|i| !i.base.item_id.is_empty()) else {
            slots.push(EquippedSlotView {
                slot: label.to_string(),
                weapon_set,
                item_id: None,
                display_name: None,
                base_name: None,
                prefix_name: None,
                suffix_name: None,
                component_name: None,
                augment_name: None,
                transmute_id: None,
                transmute_name: None,
                rarity: None,
                level_req: 0,
                armor: 0,
                set_name: None,
                icon_data_url: None,
                stats: None,
            });
            continue;
        };

        let norm_id = normalize_record_path(&eq.base.item_id);
        let entry = ref_db.find_item(&norm_id);
        let fallback_name = norm_id
            .rsplit('/')
            .next()
            .unwrap_or(&norm_id)
            .trim_end_matches(".dbr")
            .to_string();
        let base_name = entry
            .map(|e| e.name.clone())
            .unwrap_or(fallback_name);

        let prefix_name = (!eq.base.prefix_id.is_empty())
            .then(|| normalize_record_path(&eq.base.prefix_id))
            .and_then(|id| ref_db.affix_names.get(&id).cloned());
        let suffix_name = (!eq.base.suffix_id.is_empty())
            .then(|| normalize_record_path(&eq.base.suffix_id))
            .and_then(|id| ref_db.affix_names.get(&id).cloned());
        let component_name = (!eq.base.relic_id.is_empty())
            .then(|| ref_db.find_item(&eq.base.relic_id).map(|e| e.name.clone()))
            .flatten();
        let augment_name = (!eq.base.enchantment_id.is_empty())
            .then(|| ref_db.find_item(&eq.base.enchantment_id).map(|e| e.name.clone()))
            .flatten();
        let transmute_id = (!eq.base.transmute_id.is_empty())
            .then(|| normalize_record_path(&eq.base.transmute_id));
        let transmute_name = transmute_id.as_ref().map(|tid| {
            ref_db
                .find_item(tid)
                .map(|e| e.name.clone())
                .unwrap_or_else(|| {
                    tid.rsplit('/')
                        .next()
                        .unwrap_or(tid)
                        .trim_end_matches(".dbr")
                        .to_string()
                })
        });

        let mut parts = Vec::new();
        if let Some(ref p) = prefix_name {
            parts.push(p.as_str());
        }
        parts.push(base_name.as_str());
        if let Some(ref s) = suffix_name {
            parts.push(s.as_str());
        }
        let display_name = parts.join(" ");

        let armor = entry.map(|e| e.stats.armor).unwrap_or(0);
        if weapon_set.is_none() || weapon_set == Some(if use_alternate_weapons { 2 } else { 1 }) {
            total_armor += armor;
        }
        let icon_data_url = entry
            .and_then(|e| e.bitmap_path.as_ref())
            .and_then(|bmp| icon_map.get(bmp).cloned());

        slots.push(EquippedSlotView {
            slot: label.to_string(),
            weapon_set,
            item_id: Some(norm_id),
            display_name: Some(display_name),
            base_name: Some(base_name),
            prefix_name,
            suffix_name,
            component_name,
            augment_name,
            transmute_id,
            transmute_name,
            rarity: entry.map(|e| e.rarity.clone()),
            level_req: entry.map(|e| e.level_req).unwrap_or(0),
            armor,
            set_name: entry.and_then(|e| e.set_name.clone()),
            icon_data_url,
            stats: entry.map(|e| e.stats.clone()),
        });
    }

    let draft = RespecDraft::from_character(save, game_db);
    let difficulty = match save.info.difficulty {
        1 => Difficulty::Elite,
        2 => Difficulty::Ultimate,
        _ => Difficulty::Normal,
    };

    CharacterEquipmentOverview {
        name: save.header.name.clone(),
        class_name: game_db.class_display_name(&draft.selected_masteries),
        level: save.header.level,
        hardcore: save.header.hardcore != 0,
        difficulty,
        money: save.info.money,
        tributes: save.info.tributes,
        play_time_seconds: save.stats.play_time,
        deaths: save.stats.deaths,
        kills: save.stats.kills,
        total_armor,
        physique: save.bio.physique.round() as i32,
        cunning: save.bio.cunning.round() as i32,
        spirit: save.bio.spirit.round() as i32,
        health: save.bio.health.round() as i32,
        energy: save.bio.energy.round() as i32,
        use_alternate_weapons,
        slots,
    }
}
