use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::archive::{
    DbrRecord, EXPANSION_LAYERS, compute_game_dir_fingerprint, load_all_text_tags,
    load_arz_records_where, resolve_tag,
};
use crate::error::Result;
use crate::gamedata::normalize_record_path;
use crate::shrine_uids::KNOWN_SHRINE_UIDS;

const CACHE_SCHEMA_VERSION: u32 = 4;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatBlock {
    pub armor: u32,
    pub physique: i32,
    pub cunning: i32,
    pub spirit: i32,
    pub health: i32,
    pub health_pct: f32,
    pub energy: i32,
    pub offensive_ability: i32,
    pub defensive_ability: i32,
    pub attack_speed_pct: f32,
    pub cast_speed_pct: f32,
    pub run_speed_pct: f32,
    pub crit_damage_pct: f32,
    pub resistances: BTreeMap<String, i32>,
    pub max_resistances: BTreeMap<String, i32>,
    pub damage_bonuses_pct: BTreeMap<String, f32>,
    pub pet_bonuses: BTreeMap<String, f32>,
    pub plus_all_skills: u32,
    pub plus_mastery_skills: BTreeMap<String, u32>,
    pub plus_skills: BTreeMap<String, u32>,
    pub unsupported_modifiers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemEntry {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub rarity: String,
    pub level_req: u32,
    pub physique_req: u32,
    pub cunning_req: u32,
    pub spirit_req: u32,
    pub set_id: Option<String>,
    pub set_name: Option<String>,
    pub granted_skill: Option<String>,
    pub description: String,
    pub bitmap_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_data_url: Option<String>,
    pub stats: StatBlock,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterEntry {
    pub id: String,
    pub name: String,
    pub classification: String,
    pub race: String,
    pub min_level: u32,
    pub max_level: u32,
    pub base_health: u32,
    pub offensive_ability: u32,
    pub defensive_ability: u32,
    pub run_speed_pct: f32,
    pub resistances: BTreeMap<String, i32>,
    pub skills: Vec<String>,
    pub is_shattered_realm: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SrShardScale {
    pub shard: u32,
    pub enemy_level_offset: i32,
    pub health_multiplier_pct: f32,
    pub damage_multiplier_pct: f32,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PetEntry {
    pub id: String,
    pub name: String,
    pub source_skill_id: String,
    pub source_skill_name: String,
    pub scales_with_player: bool,
    pub base_health: u32,
    pub run_speed_pct: f32,
    pub attack_speed_pct: f32,
    pub resistances: BTreeMap<String, i32>,
    pub skills: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShrineEntry {
    pub id: String,
    pub name: String,
    pub act: u8,
    pub uid_hex: Option<String>,
    pub normal_active: bool,
    pub elite_active: bool,
    pub ultimate_active: bool,
    pub normal_locked: bool,
    pub elite_locked: bool,
    pub ultimate_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceDatabase {
    pub schema_version: u32,
    pub fingerprint: String,
    pub items: Vec<ItemEntry>,
    pub monsters: Vec<MonsterEntry>,
    pub sr_monsters: Vec<MonsterEntry>,
    pub sr_scaling: Vec<SrShardScale>,
    pub pets: Vec<PetEntry>,
    pub shrines: Vec<ShrineEntry>,
    pub affix_names: BTreeMap<String, String>,
}

impl ReferenceDatabase {
    pub fn load_or_build(game_dir: &Path, cache_dir: Option<&Path>) -> Result<Self> {
        let fingerprint = compute_game_dir_fingerprint(game_dir);
        let cache_file = cache_dir.map(|d| {
            d.join(format!(
                "reference_db_v{CACHE_SCHEMA_VERSION}_{}.json",
                &fingerprint[..16]
            ))
        });

        if let Some(ref path) = cache_file
            && path.is_file()
            && let Ok(bytes) = std::fs::read(path)
            && let Ok(cached) = serde_json::from_slice::<ReferenceDatabase>(&bytes)
            && cached.schema_version == CACHE_SCHEMA_VERSION
            && cached.fingerprint == fingerprint
        {
            return Ok(cached);
        }

        let built = build_reference_database(game_dir, fingerprint)?;
        if let Some(ref path) = cache_file
            && let Some(parent) = path.parent()
        {
            let _ = std::fs::create_dir_all(parent);
            if let Ok(bytes) = serde_json::to_vec(&built) {
                let _ = crate::backup::atomic_write(path, &bytes);
            }
        }
        Ok(built)
    }

    pub fn find_item(&self, item_id: &str) -> Option<&ItemEntry> {
        let norm = normalize_record_path(item_id);
        self.items.iter().find(|i| i.id == norm)
    }
}

fn should_index_reference_record(name: &str) -> bool {
    if name.starts_with("records/items/") {
        return !name.starts_with("records/items/loottables/")
            && !name.starts_with("records/items/lootchests/")
            && !name.starts_with("records/items/testitems/")
            && !name.starts_with("records/items/crafting/crafting_")
            && !name.contains("/enemygear/");
    }
    if name.starts_with("records/creatures/enemies/") {
        return !name.contains("/anm/") && !name.contains("/test");
    }
    if name.starts_with("records/endlessdungeon/") {
        return name.starts_with("records/endlessdungeon/creatures/enemies/")
            || name.starts_with("records/endlessdungeon/mutators/")
            || name.starts_with("records/endlessdungeon/scaling/");
    }
    if name.starts_with("records/skills/") {
        return !name.contains("/old/");
    }
    if name.starts_with("records/creatures/pc/") {
        return true;
    }
    if name.starts_with("records/interactive/") && name.contains("shrine") {
        return true;
    }
    false
}

fn build_reference_database(game_dir: &Path, fingerprint: String) -> Result<ReferenceDatabase> {
    let tags = load_all_text_tags(game_dir).unwrap_or_default();
    let mut records: HashMap<String, DbrRecord> = HashMap::new();

    for (idx, (_, arz_rel, _, _)) in EXPANSION_LAYERS.iter().enumerate() {
        let arz_path = game_dir.join(arz_rel);
        if arz_path.is_file() {
            match load_arz_records_where(&arz_path, should_index_reference_record, &mut records) {
                Ok(()) => {}
                Err(err) if idx == 0 => return Err(err),
                Err(_) => {}
            }
        }
    }

    let mut set_names: HashMap<String, String> = HashMap::new();
    for (id, rec) in &records {
        let tpl = rec
            .first("templateName")
            .map(normalize_record_path)
            .unwrap_or_default();
        if tpl.ends_with("itemset.tpl") {
            let name = resolve_tag(&tags, rec.first("setName"), id);
            set_names.insert(id.clone(), name);
        }
    }

    let mut items = Vec::new();
    let mut affix_names = BTreeMap::new();
    let mut monsters = Vec::new();
    let mut sr_monsters = Vec::new();
    let mut pet_candidates: Vec<(String, String, String)> = Vec::new();
    let mut shrine_records: Vec<(&String, &DbrRecord)> = Vec::new();

    for (id, rec) in &records {
        let tpl = rec
            .first("templateName")
            .map(normalize_record_path)
            .unwrap_or_default();

        if id.starts_with("records/items/lootaffixes/") {
            if let Some(tag) = rec.first("lootRandomizerName").filter(|s| !s.is_empty()) {
                let resolved = resolve_tag(&tags, Some(tag), "");
                if !resolved.is_empty() && !(resolved == tag && resolved.starts_with("tag")) {
                    affix_names.insert(id.clone(), resolved);
                }
            }
        } else if id.starts_with("records/items/") {
            if let Some(item) = parse_item(id, rec, &tpl, &tags, &set_names) {
                items.push(item);
            }
        } else if id.starts_with("records/endlessdungeon/creatures/enemies/") {
            if let Some(m) = parse_monster(id, rec, &tpl, &tags, true) {
                sr_monsters.push(m);
            }
        } else if id.starts_with("records/creatures/enemies/") {
            if let Some(m) = parse_monster(id, rec, &tpl, &tags, false) {
                monsters.push(m);
            }
        } else if id.starts_with("records/skills/")
            && !id.contains("/boss")
            && !id.contains("/monster")
            && !id.contains("/nonplayer")
            && !id.contains("/enemies")
        {
            for spawn_key in ["spawnObjects", "petSkillName"] {
                for target in rec.all(spawn_key) {
                    if !target.is_empty() {
                        let Some(raw_skill_tag) = rec
                            .first("skillDisplayName")
                            .filter(|s| !s.is_empty())
                        else {
                            continue;
                        };
                        let skill_name = resolve_tag(&tags, Some(raw_skill_tag), "");
                        if is_internal_identifier(&skill_name) {
                            continue;
                        }
                        pet_candidates.push((
                            normalize_record_path(target),
                            id.clone(),
                            skill_name,
                        ));
                    }
                }
            }
        } else if id.starts_with("records/interactive/") && id.contains("shrine") {
            shrine_records.push((id, rec));
        }
    }

    let mut pets: Vec<PetEntry> = Vec::new();
    let mut seen_pets = HashMap::<(String, String), usize>::new();
    for (pet_id, skill_id, skill_name) in pet_candidates {
        let Some(pet_rec) = records.get(&pet_id) else {
            continue;
        };
        let tpl = pet_rec
            .first("templateName")
            .map(normalize_record_path)
            .unwrap_or_default();
        if !(tpl.contains("pet") || tpl.contains("monster") || pet_rec.first("description").is_some()) {
            continue;
        }
        let name = resolve_tag(&tags, pet_rec.first("description"), "");
        if is_internal_identifier(&name) {
            continue;
        }
        let scales_with_player = tpl.contains("petplayerscaling")
            || pet_rec.first("scaleWithPlayer").is_some_and(|v| v == "1")
            || pet_rec
                .first("petBonusName")
                .is_some_and(|v| v.to_ascii_lowercase().contains("player"));
        let resistances = extract_resistances(pet_rec);
        let skills = extract_creature_skills(pet_rec, &records, &tags);
        let base_health = pet_rec
            .first_u32("characterLife")
            .or_else(|| pet_rec.first_u32("life"))
            .unwrap_or(0);
        let entry = PetEntry {
            id: pet_id,
            name: name.clone(),
            source_skill_id: skill_id,
            source_skill_name: skill_name.clone(),
            scales_with_player,
            base_health,
            run_speed_pct: pet_rec.first_f32("characterRunSpeed").unwrap_or(100.0),
            attack_speed_pct: pet_rec.first_f32("characterAttackSpeed").unwrap_or(100.0),
            resistances,
            skills,
        };
        let dedupe_key = (name.to_ascii_lowercase(), skill_name.to_ascii_lowercase());
        if let Some(&existing_idx) = seen_pets.get(&dedupe_key) {
            if entry.base_health > pets[existing_idx].base_health
                || (entry.base_health == pets[existing_idx].base_health
                    && entry.skills.len() > pets[existing_idx].skills.len())
            {
                pets[existing_idx] = entry;
            }
        } else {
            seen_pets.insert(dedupe_key, pets.len());
            pets.push(entry);
        }
    }

    let shrines = build_shrines(&shrine_records, &tags);
    let sr_scaling = default_sr_scaling();

    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    monsters.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    sr_monsters.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    pets.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(ReferenceDatabase {
        schema_version: CACHE_SCHEMA_VERSION,
        fingerprint,
        items,
        monsters,
        sr_monsters,
        sr_scaling,
        pets,
        shrines,
        affix_names,
    })
}

fn is_internal_identifier(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return true;
    }
    if t.starts_with("tag") && !t.contains(' ') {
        return true;
    }
    if !t.contains(' ') && (t.contains('_') || t.contains('/') || t.contains('\\') || t.ends_with(".dbr")) {
        return true;
    }
    false
}

fn parse_item(
    id: &str,
    rec: &DbrRecord,
    tpl: &str,
    tags: &HashMap<String, String>,
    set_names: &HashMap<String, String>,
) -> Option<ItemEntry> {
    if tpl.ends_with("itemset.tpl") || tpl.ends_with("loottable.tpl") || tpl.is_empty() {
        return None;
    }
    let name_tag = rec
        .first("itemNameTag")
        .or_else(|| rec.first("description"))
        .filter(|s| !s.is_empty())?;
    let name = resolve_tag(tags, Some(name_tag), "");
    if is_internal_identifier(&name) {
        return None;
    }

    let slot = classify_item_slot(rec, tpl, id);
    let rarity = classify_item_rarity(rec, tpl);
    let set_id = rec
        .first("itemSetName")
        .filter(|s| !s.is_empty())
        .map(normalize_record_path);
    let set_name = set_id.as_ref().and_then(|sid| set_names.get(sid).cloned());
    let granted_skill = rec
        .first("itemSkillName")
        .filter(|s| !s.is_empty())
        .map(normalize_record_path);
    let raw_desc = resolve_tag(tags, rec.first("itemText"), "");
    let description = if is_internal_identifier(&raw_desc) {
        String::new()
    } else {
        raw_desc
    };
    let bitmap_path = rec
        .first("bitmap")
        .or_else(|| rec.first("artifactBitmap"))
        .or_else(|| rec.first("relicBitmap"))
        .or_else(|| rec.first("shardBitmap"))
        .filter(|s| !s.is_empty())
        .map(|s| crate::archive::normalize_tex_key(s, "items/"));
    let stats = extract_stat_block(rec);

    Some(ItemEntry {
        id: id.to_string(),
        name,
        slot,
        rarity,
        level_req: rec.first_u32("levelRequirement").unwrap_or(0),
        physique_req: rec.first_u32("strengthRequirement").unwrap_or(0),
        cunning_req: rec.first_u32("dexterityRequirement").unwrap_or(0),
        spirit_req: rec.first_u32("intelligenceRequirement").unwrap_or(0),
        set_id,
        set_name,
        granted_skill,
        description,
        bitmap_path,
        icon_data_url: None,
        stats,
    })
}

fn classify_item_slot(rec: &DbrRecord, tpl: &str, id: &str) -> String {
    let class = rec.first("Class").unwrap_or("");
    if tpl.contains("itemartifactformula") || class.contains("Formula") || id.contains("/blueprints/") {
        return "Blueprint".to_string();
    }
    if tpl.contains("itemrelic") || class.contains("Relic") {
        return "Component".to_string();
    }
    if tpl.contains("itemenchantment") || class.contains("Enchantment") {
        return "Augment".to_string();
    }
    if tpl.contains("itemartifact") || class.contains("Artifact") {
        return "Relic".to_string();
    }
    if tpl.contains("armor_head") || class.contains("ArmorProtective_Head") {
        return "Head".to_string();
    }
    if tpl.contains("armor_torso") || class.contains("ArmorProtective_UpperBody") {
        return "Chest".to_string();
    }
    if tpl.contains("armor_shoulders") || class.contains("ArmorProtective_Shoulders") {
        return "Shoulders".to_string();
    }
    if tpl.contains("armor_forearm") || class.contains("ArmorProtective_Forearm") {
        return "Hands".to_string();
    }
    if tpl.contains("armor_lowerbody") || class.contains("ArmorProtective_LowerBody") {
        return "Legs".to_string();
    }
    if tpl.contains("armor_greaves") || class.contains("ArmorProtective_LowerBody") || id.contains("/feet/") {
        return "Feet".to_string();
    }
    if tpl.contains("armor_waist") || class.contains("ArmorProtective_Waist") {
        return "Waist".to_string();
    }
    if tpl.contains("jewelry_amulet") || class.contains("ArmorJewelry_Amulet") {
        return "Amulet".to_string();
    }
    if tpl.contains("jewelry_ring") || class.contains("ArmorJewelry_Ring") {
        return "Ring".to_string();
    }
    if tpl.contains("jewelry_medal") || class.contains("ArmorJewelry_Medal") {
        return "Medal".to_string();
    }
    if tpl.contains("weaponarmor_shield") || class.contains("WeaponArmor_Shield") {
        return "Shield".to_string();
    }
    if tpl.contains("weaponarmor_offhand") || class.contains("WeaponArmor_Offhand") {
        return "Off-Hand".to_string();
    }
    if tpl.contains("weaponmelee_") || tpl.contains("weaponhunting_") || tpl.contains("weaponmagical_") {
        if tpl.contains("2h") || class.contains("2h") || class.contains("Ranged2h") {
            return "Weapon 2H".to_string();
        }
        return "Weapon 1H".to_string();
    }
    if tpl.contains("oneshot") || id.contains("/consumables/") {
        return "Consumable".to_string();
    }
    "Other".to_string()
}

fn classify_item_rarity(rec: &DbrRecord, tpl: &str) -> String {
    match rec.first("itemClassification").unwrap_or("") {
        "Legendary" => "Legendary".to_string(),
        "Epic" => "Epic".to_string(),
        "Rare" => "Rare".to_string(),
        "Magical" => "Magical".to_string(),
        "Common" => "Common".to_string(),
        "Quest" => "Quest".to_string(),
        other if !other.is_empty() => other.to_string(),
        _ if tpl.contains("quest") => "Quest".to_string(),
        _ => "Common".to_string(),
    }
}

pub fn extract_stat_block(rec: &DbrRecord) -> StatBlock {
    let mut s = StatBlock {
        armor: rec
            .first_u32("defensiveProtection")
            .or_else(|| rec.first_u32("armorProtection"))
            .unwrap_or(0),
        physique: rec.first_i32("characterStrength").unwrap_or(0),
        cunning: rec.first_i32("characterDexterity").unwrap_or(0),
        spirit: rec.first_i32("characterIntelligence").unwrap_or(0),
        health: rec.first_i32("characterLife").unwrap_or(0),
        health_pct: rec.first_f32("characterLifeModifier").unwrap_or(0.0),
        energy: rec.first_i32("characterMana").unwrap_or(0),
        offensive_ability: rec.first_i32("characterOffensiveAbility").unwrap_or(0),
        defensive_ability: rec.first_i32("characterDefensiveAbility").unwrap_or(0),
        attack_speed_pct: rec.first_f32("characterAttackSpeedModifier").unwrap_or(0.0),
        cast_speed_pct: rec.first_f32("characterSpellCastSpeedModifier").unwrap_or(0.0),
        run_speed_pct: rec.first_f32("characterRunSpeedModifier").unwrap_or(0.0),
        crit_damage_pct: rec.first_f32("offensiveCritDamageModifier").unwrap_or(0.0),
        resistances: extract_resistances(rec),
        max_resistances: extract_max_resistances(rec),
        damage_bonuses_pct: extract_damage_bonuses(rec),
        pet_bonuses: BTreeMap::new(),
        plus_all_skills: rec.first_u32("augmentAllLevel").unwrap_or(0),
        plus_mastery_skills: BTreeMap::new(),
        plus_skills: BTreeMap::new(),
        unsupported_modifiers: Vec::new(),
    };

    for i in 1..=4 {
        if let Some(m_name) = rec.first(&format!("augmentMasteryName{i}"))
            && let Some(lvl) = rec.first_u32(&format!("augmentMasteryLevel{i}"))
            && !m_name.is_empty()
            && lvl > 0
        {
            *s.plus_mastery_skills
                .entry(normalize_record_path(m_name))
                .or_insert(0) += lvl;
        }
        if let Some(sk_name) = rec.first(&format!("augmentSkillName{i}"))
            && let Some(lvl) = rec.first_u32(&format!("augmentSkillLevel{i}"))
            && !sk_name.is_empty()
            && lvl > 0
        {
            *s.plus_skills
                .entry(normalize_record_path(sk_name))
                .or_insert(0) += lvl;
        }
    }

    if rec.first("itemSkillName").is_some_and(|v| !v.is_empty()) {
        s.unsupported_modifiers
            .push("Item-granted active/proc skill not folded into static sheet".to_string());
    }
    if rec.first("conversionInType").is_some_and(|v| !v.is_empty()) {
        s.unsupported_modifiers
            .push("Damage conversion modifier present (static DPS preview only)".to_string());
    }
    if rec.first("petBonusName").is_some_and(|v| !v.is_empty()) {
        s.pet_bonuses.insert("Has Pet Bonus Record".to_string(), 1.0);
    }

    s
}

fn extract_resistances(rec: &DbrRecord) -> BTreeMap<String, i32> {
    let mapping = [
        ("defensiveFire", "Fire"),
        ("defensiveCold", "Cold"),
        ("defensiveLightning", "Lightning"),
        ("defensiveElementalResistance", "Elemental"),
        ("defensivePoison", "Poison & Acid"),
        ("defensivePierce", "Pierce"),
        ("defensiveBleeding", "Bleeding"),
        ("defensiveLife", "Vitality"),
        ("defensiveAether", "Aether"),
        ("defensiveChaos", "Chaos"),
        ("defensivePhysical", "Physical"),
        ("defensiveStun", "Stun"),
        ("defensiveFreeze", "Freeze"),
        ("defensiveTrap", "Trap"),
    ];
    let mut out = BTreeMap::new();
    for (field, label) in mapping {
        if let Some(v) = rec.first_i32(field)
            && v != 0
        {
            out.insert(label.to_string(), v);
        }
    }
    out
}

fn extract_max_resistances(rec: &DbrRecord) -> BTreeMap<String, i32> {
    let mapping = [
        ("defensiveFireMaxResist", "Fire"),
        ("defensiveColdMaxResist", "Cold"),
        ("defensiveLightningMaxResist", "Lightning"),
        ("defensivePoisonMaxResist", "Poison & Acid"),
        ("defensivePierceMaxResist", "Pierce"),
        ("defensiveBleedingMaxResist", "Bleeding"),
        ("defensiveLifeMaxResist", "Vitality"),
        ("defensiveAetherMaxResist", "Aether"),
        ("defensiveChaosMaxResist", "Chaos"),
        ("defensiveAllMaxResist", "All"),
    ];
    let mut out = BTreeMap::new();
    for (field, label) in mapping {
        if let Some(v) = rec.first_i32(field)
            && v != 0
        {
            out.insert(label.to_string(), v);
        }
    }
    out
}

fn extract_damage_bonuses(rec: &DbrRecord) -> BTreeMap<String, f32> {
    let mapping = [
        ("offensivePhysicalModifier", "Physical"),
        ("offensivePierceModifier", "Pierce"),
        ("offensiveFireModifier", "Fire"),
        ("offensiveColdModifier", "Cold"),
        ("offensiveLightningModifier", "Lightning"),
        ("offensiveElementalModifier", "Elemental"),
        ("offensivePoisonModifier", "Acid"),
        ("offensiveLifeModifier", "Vitality"),
        ("offensiveAetherModifier", "Aether"),
        ("offensiveChaosModifier", "Chaos"),
        ("offensiveSlowBleedingModifier", "Bleeding"),
        ("offensiveTotalDamageModifier", "All Damage"),
    ];
    let mut out = BTreeMap::new();
    for (field, label) in mapping {
        if let Some(v) = rec.first_f32(field)
            && v.abs() > 0.01
        {
            out.insert(label.to_string(), v);
        }
    }
    out
}

fn parse_monster(
    id: &str,
    rec: &DbrRecord,
    tpl: &str,
    tags: &HashMap<String, String>,
    is_shattered_realm: bool,
) -> Option<MonsterEntry> {
    if !tpl.contains("monster") {
        return None;
    }
    let name_tag = rec
        .first("description")
        .or_else(|| rec.first("characterName"))
        .filter(|s| !s.is_empty())?;
    let name = resolve_tag(tags, Some(name_tag), "");
    if is_internal_identifier(&name) {
        return None;
    }

    let classification = rec
        .first("monsterClassification")
        .filter(|s| !s.is_empty())
        .unwrap_or("Common")
        .to_string();
    let race = rec
        .first("characterRacialProfile")
        .filter(|s| !s.is_empty())
        .unwrap_or("Unknown")
        .to_string();
    let min_level = rec.first_u32("charLevel").unwrap_or(1);
    let max_level = rec.first_u32("maxLevel").unwrap_or(min_level);

    let mut skills = Vec::new();
    for i in 1..=12 {
        if let Some(sk) = rec.first(&format!("skillName{i}"))
            && !sk.is_empty()
        {
            skills.push(
                sk.rsplit(['/', '\\'])
                    .next()
                    .unwrap_or(sk)
                    .trim_end_matches(".dbr")
                    .to_string(),
            );
        }
    }

    Some(MonsterEntry {
        id: id.to_string(),
        name,
        classification,
        race,
        min_level,
        max_level,
        base_health: rec.first_u32("characterLife").unwrap_or(0),
        offensive_ability: rec.first_u32("characterOffensiveAbility").unwrap_or(0),
        defensive_ability: rec.first_u32("characterDefensiveAbility").unwrap_or(0),
        run_speed_pct: rec.first_f32("characterRunSpeed").unwrap_or(100.0),
        resistances: extract_resistances(rec),
        skills,
        is_shattered_realm,
    })
}

fn extract_creature_skills(
    rec: &DbrRecord,
    records: &HashMap<String, DbrRecord>,
    tags: &HashMap<String, String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for i in 1..=10 {
        if let Some(sk) = rec.first(&format!("skillName{i}"))
            && !sk.is_empty()
        {
            let norm = normalize_record_path(sk);
            let fallback = norm
                .rsplit('/')
                .next()
                .unwrap_or(&norm)
                .trim_end_matches(".dbr");
            let label = records
                .get(&norm)
                .and_then(|r| r.first("skillDisplayName"))
                .map(|t| resolve_tag(tags, Some(t), fallback))
                .unwrap_or_else(|| fallback.to_string());
            if !out.contains(&label) {
                out.push(label);
            }
        }
    }
    out
}

fn build_shrines(
    shrine_records: &[(&String, &DbrRecord)],
    tags: &HashMap<String, String>,
) -> Vec<ShrineEntry> {
    let mut by_norm_name: HashMap<String, (&String, &DbrRecord)> = HashMap::new();
    for &(id, rec) in shrine_records {
        let name = resolve_tag(tags, rec.first("journalTag"), "");
        if !name.is_empty() {
            by_norm_name.insert(normalize_label(&name), (id, rec));
        }
    }

    let mut out = Vec::new();
    for known in KNOWN_SHRINE_UIDS {
        let uid_hex = known
            .uid
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let norm_known = normalize_label(known.name);
        let matched = by_norm_name.get(&norm_known).or_else(|| {
            by_norm_name
                .iter()
                .find(|(k, _)| k.contains(&norm_known) || norm_known.contains(k.as_str()))
                .map(|(_, v)| v)
        });
        let (id, normal_active, elite_active, ultimate_active, normal_locked, elite_locked, ultimate_locked) =
            if let Some(&(rec_id, rec)) = matched {
                (
                    rec_id.clone(),
                    !rec.first_bool("normalDisabled"),
                    !rec.first_bool("epicDisabled"),
                    !rec.first_bool("legendaryDisabled"),
                    rec.first_bool("normalLocked"),
                    rec.first_bool("epicLocked"),
                    rec.first_bool("legendaryLocked"),
                )
            } else {
                (
                    format!("uid:{uid_hex}"),
                    true,
                    true,
                    true,
                    false,
                    false,
                    false,
                )
            };

        out.push(ShrineEntry {
            id,
            name: known.name.to_string(),
            act: known.act,
            uid_hex: Some(uid_hex),
            normal_active,
            elite_active,
            ultimate_active,
            normal_locked,
            elite_locked,
            ultimate_locked,
        });
    }
    out
}

fn normalize_label(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn default_sr_scaling() -> Vec<SrShardScale> {
    vec![
        SrShardScale {
            shard: 1,
            enemy_level_offset: 0,
            health_multiplier_pct: 100.0,
            damage_multiplier_pct: 100.0,
            description: "Entry Shattered Realm shards; baseline boss HP and damage.".into(),
        },
        SrShardScale {
            shard: 20,
            enemy_level_offset: 4,
            health_multiplier_pct: 165.0,
            damage_multiplier_pct: 125.0,
            description: "Early farming tier; additional boss room mutators begin scaling.".into(),
        },
        SrShardScale {
            shard: 30,
            enemy_level_offset: 7,
            health_multiplier_pct: 235.0,
            damage_multiplier_pct: 148.0,
            description: "Standard v1.2+ Ultimate loot sweet spot (post-rebalance SR 30–31).".into(),
        },
        SrShardScale {
            shard: 36,
            enemy_level_offset: 10,
            health_multiplier_pct: 310.0,
            damage_multiplier_pct: 175.0,
            description: "High endgame benchmark shard; heavy boss HP and burst scaling.".into(),
        },
        SrShardScale {
            shard: 45,
            enemy_level_offset: 14,
            health_multiplier_pct: 470.0,
            damage_multiplier_pct: 230.0,
            description: "Deep push shard; severe enemy health, OA/DA, and damage scaling.".into(),
        },
    ]
}
