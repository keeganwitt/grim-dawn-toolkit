use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use gd_core::backup::{BackupManager, verify_source_unchanged};
use gd_core::discovery::{
    SaveSourceKind, detect_game_install_dirs, discover_save_roots, scan_characters, sha256_hex,
};
use gd_core::gamedata::{ConstellationDef, DevotionStarDef, GameDatabase, MasteryDef, SkillDef};
use gd_core::respec::{RespecDraft, apply_respec_to_save, validate_respec};
use gd_core::save::CharacterSave;
use gd_core::save::header::{CharBio, CharHeader, CharInfo, Uid};
use gd_core::save::items::{CharInventory, CharStash};
use gd_core::save::skills::{CharSkill, SkillList};
use gd_core::save::ui_stats::{CharStats, DifficultyStats, UiSettings, UiSkillSet, UiSlot, UiWeaponSkill};
use gd_core::save::world::{
    FactionList, MarkerList, NoteList, RespawnList, ShrineList, TeleportList, TutorialList,
};
use gd_core::GdError;

fn synthetic_db() -> GameDatabase {
    let mut class_names = BTreeMap::new();
    class_names.insert("tagSkillClassName01".into(), "Soldier".into());
    class_names.insert("tagSkillClassName02".into(), "Demolitionist".into());
    class_names.insert("tagSkillClassName03".into(), "Occultist".into());
    class_names.insert("tagSkillClassName0102".into(), "Commando".into());
    class_names.insert("tagSkillClassName0103".into(), "Witchblade".into());

    let soldier = MasteryDef {
        index: 1,
        tree_id: "records/skills/playerclass01/_classtree_class01.dbr".into(),
        name: "Soldier".into(),
        mastery_bar_skill_id: "records/skills/playerclass01/_classtraining_class01.dbr".into(),
        max_mastery_level: 50,
        icon: None,
        portrait: None,
        skills: vec![
            SkillDef {
                id: "records/skills/playerclass01/_classtraining_class01.dbr".into(),
                name: "Soldier Mastery".into(),
                description: String::new(),
                mastery_index: 1,
                is_mastery_bar: true,
                is_transmuter: false,
                is_modifier: false,
                tier: 0,
                required_mastery_points: 0,
                max_level: 50,
                ultimate_level: 50,
                dependencies: vec![],
                dependency_all: false,
                connector_from: None,
                pos_x: 0,
                pos_y: 0,
                is_circular: false,
                icon_up: None,
                icon_down: None,
            },
            SkillDef {
                id: "records/skills/playerclass01/cadence1.dbr".into(),
                name: "Cadence".into(),
                description: String::new(),
                mastery_index: 1,
                is_mastery_bar: false,
                is_transmuter: false,
                is_modifier: false,
                tier: 1,
                required_mastery_points: 1,
                max_level: 16,
                ultimate_level: 26,
                dependencies: vec![],
                dependency_all: false,
                connector_from: None,
                pos_x: 50,
                pos_y: 100,
                is_circular: false,
                icon_up: None,
                icon_down: None,
            },
            SkillDef {
                id: "records/skills/playerclass01/cadence2.dbr".into(),
                name: "Fighting Form".into(),
                description: String::new(),
                mastery_index: 1,
                is_mastery_bar: false,
                is_transmuter: false,
                is_modifier: true,
                tier: 3,
                required_mastery_points: 10,
                max_level: 12,
                ultimate_level: 22,
                dependencies: vec!["records/skills/playerclass01/cadence1.dbr".into()],
                dependency_all: false,
                connector_from: Some("records/skills/playerclass01/cadence1.dbr".into()),
                pos_x: 150,
                pos_y: 100,
                is_circular: true,
                icon_up: None,
                icon_down: None,
            },
        ],
    };

    let demo = MasteryDef {
        index: 2,
        tree_id: "records/skills/playerclass02/_classtree_class02.dbr".into(),
        name: "Demolitionist".into(),
        mastery_bar_skill_id: "records/skills/playerclass02/_classtraining_class02.dbr".into(),
        max_mastery_level: 50,
        icon: None,
        portrait: None,
        skills: vec![
            SkillDef {
                id: "records/skills/playerclass02/_classtraining_class02.dbr".into(),
                name: "Demolitionist Mastery".into(),
                description: String::new(),
                mastery_index: 2,
                is_mastery_bar: true,
                is_transmuter: false,
                is_modifier: false,
                tier: 0,
                required_mastery_points: 0,
                max_level: 50,
                ultimate_level: 50,
                dependencies: vec![],
                dependency_all: false,
                connector_from: None,
                pos_x: 0,
                pos_y: 0,
                is_circular: false,
                icon_up: None,
                icon_down: None,
            },
            SkillDef {
                id: "records/skills/playerclass02/firestrike1.dbr".into(),
                name: "Fire Strike".into(),
                description: String::new(),
                mastery_index: 2,
                is_mastery_bar: false,
                is_transmuter: false,
                is_modifier: false,
                tier: 1,
                required_mastery_points: 1,
                max_level: 12,
                ultimate_level: 22,
                dependencies: vec![],
                dependency_all: false,
                connector_from: None,
                pos_x: 50,
                pos_y: 50,
                is_circular: false,
                icon_up: None,
                icon_down: None,
            },
        ],
    };

    let occultist = MasteryDef {
        index: 3,
        tree_id: "records/skills/playerclass03/_classtree_class03.dbr".into(),
        name: "Occultist".into(),
        mastery_bar_skill_id: "records/skills/playerclass03/_classtraining_class03.dbr".into(),
        max_mastery_level: 50,
        icon: None,
        portrait: None,
        skills: vec![
            SkillDef {
                id: "records/skills/playerclass03/_classtraining_class03.dbr".into(),
                name: "Occultist Mastery".into(),
                description: String::new(),
                mastery_index: 3,
                is_mastery_bar: true,
                is_transmuter: false,
                is_modifier: false,
                tier: 0,
                required_mastery_points: 0,
                max_level: 50,
                ultimate_level: 50,
                dependencies: vec![],
                dependency_all: false,
                connector_from: None,
                pos_x: 0,
                pos_y: 0,
                is_circular: false,
                icon_up: None,
                icon_down: None,
            },
            SkillDef {
                id: "records/skills/playerclass03/curse1.dbr".into(),
                name: "Curse of Frailty".into(),
                description: String::new(),
                mastery_index: 3,
                is_mastery_bar: false,
                is_transmuter: false,
                is_modifier: false,
                tier: 1,
                required_mastery_points: 1,
                max_level: 10,
                ultimate_level: 20,
                dependencies: vec![],
                dependency_all: false,
                connector_from: None,
                pos_x: 50,
                pos_y: 50,
                is_circular: false,
                icon_up: None,
                icon_down: None,
            },
        ],
    };

    let crossroads = ConstellationDef {
        id: "records/ui/skills/devotion/constellation_crossroads_chaos.dbr".into(),
        name: "Crossroads (Chaos)".into(),
        description: String::new(),
        required_affinities: BTreeMap::new(),
        granted_affinities: BTreeMap::from([("Chaos".into(), 1)]),
        stars: vec![DevotionStarDef {
            index: 1,
            skill_id: "records/skills/devotion/crossroads_chaos.dbr".into(),
            name: "Chaos Node".into(),
            description: String::new(),
            pos_x: 0,
            pos_y: 0,
            has_celestial_power: false,
        }],
    };

    let fiend = ConstellationDef {
        id: "records/ui/skills/devotion/constellation_fiend.dbr".into(),
        name: "Fiend".into(),
        description: String::new(),
        required_affinities: BTreeMap::from([("Chaos".into(), 1)]),
        granted_affinities: BTreeMap::from([("Chaos".into(), 3)]),
        stars: vec![
            DevotionStarDef {
                index: 1,
                skill_id: "records/skills/devotion/fiend_1.dbr".into(),
                name: "Fiend Star 1".into(),
                description: String::new(),
                pos_x: 10,
                pos_y: 10,
                has_celestial_power: false,
            },
            DevotionStarDef {
                index: 2,
                skill_id: "records/skills/devotion/fiend_2.dbr".into(),
                name: "Flame Torrent".into(),
                description: String::new(),
                pos_x: 20,
                pos_y: 20,
                has_celestial_power: true,
            },
        ],
    };

    GameDatabase {
        game_dir: None,
        expansions_detected: vec!["Synthetic".into()],
        base_physique: 50,
        base_cunning: 50,
        base_spirit: 50,
        attribute_points_per_click: 8,
        max_devotion_points: 55,
        mastery_tier_levels: vec![1, 5, 10, 15, 20, 25, 32, 40, 50],
        masteries: vec![soldier, demo, occultist],
        class_names,
        constellations: vec![crossroads, fiend],
    }
}

fn synthetic_save() -> CharacterSave {
    let empty_uid = Uid([0; 16]);
    let empty_diff = || DifficultyStats {
        greatest_monster_killed_name: String::new(),
        greatest_monster_killed_level: 0,
        greatest_monster_killed_life_and_mana: 0,
        last_monster_hit: String::new(),
        last_monster_hit_by: String::new(),
        nemesis_kills: 0,
    };
    let empty_weapon = || UiWeaponSkill {
        primary_skill: String::new(),
        secondary_skill: String::new(),
        active: 0,
    };

    CharacterSave {
        key_seed: 0x0012_3456,
        header: CharHeader {
            version: 2,
            name: "TestHero".into(),
            sex: 1,
            class_id: "tagSkillClassName0102".into(),
            level: 20,
            hardcore: 0,
            expansion_status: 3,
        },
        version: 8,
        uid: empty_uid.clone(),
        info: CharInfo {
            version: 5,
            is_in_main_quest: 1,
            has_been_in_game: 1,
            difficulty: 0,
            greatest_campaign_difficulty: 0,
            money: 12345,
            greatest_crucible_difficulty: 0,
            tributes: 0,
            compass_state: 3,
            loot_mode: 0,
            skill_window_help: 1,
            alternate_config: 0,
            alternate_config_enabled: 0,
            texture: String::new(),
            loot_filters: vec![1, 0, 1],
        },
        bio: CharBio {
            version: 8,
            level: 20,
            experience: 50_000,
            modifier_points: 2,
            skill_points: 4,
            devotion_points: 1,
            total_devotion: 4,
            physique: 50.0 + 10.0 * 8.0,
            cunning: 50.0 + 5.0 * 8.0,
            spirit: 50.0 + 2.0 * 8.0,
            health: 2000.0,
            energy: 600.0,
        },
        inventory: CharInventory {
            version: 4,
            flag: 0,
            focused: 0,
            selected: 0,
            sacks: vec![],
            equipment: None,
        },
        stash: CharStash {
            version: 6,
            pages: vec![],
        },
        respawns: RespawnList {
            version: 1,
            uid_lists: [vec![], vec![], vec![]],
            spawns: [empty_uid.clone(), empty_uid.clone(), empty_uid],
        },
        teleports: TeleportList {
            version: 1,
            uid_lists: [vec![], vec![], vec![]],
        },
        markers: MarkerList {
            version: 1,
            uid_lists: [vec![], vec![], vec![]],
        },
        shrines: ShrineList {
            version: 2,
            uid_lists: [vec![], vec![], vec![], vec![], vec![], vec![]],
        },
        skills: SkillList {
            version: 6,
            skills: vec![
                CharSkill {
                    name: "records/skills/default/defaultweaponattack.dbr".into(),
                    level: 1,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 0,
                    experience: 0,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                },
                CharSkill {
                    name: "records/skills/playerclass01/_classtraining_class01.dbr".into(),
                    level: 10,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 0,
                    experience: 0,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                },
                CharSkill {
                    name: "records/skills/playerclass01/cadence1.dbr".into(),
                    level: 5,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 0,
                    experience: 0,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                },
                CharSkill {
                    name: "records/skills/playerclass01/cadence2.dbr".into(),
                    level: 3,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 0,
                    experience: 0,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                },
                CharSkill {
                    name: "records/skills/playerclass02/_classtraining_class02.dbr".into(),
                    level: 5,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 0,
                    experience: 0,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                },
                CharSkill {
                    name: "records/skills/playerclass02/firestrike1.dbr".into(),
                    level: 4,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 0,
                    experience: 0,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                },
                CharSkill {
                    name: "records/skills/devotion/crossroads_chaos.dbr".into(),
                    level: 1,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 1,
                    experience: 0,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                },
                CharSkill {
                    name: "records/skills/devotion/fiend_1.dbr".into(),
                    level: 1,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 1,
                    experience: 0,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                },
                CharSkill {
                    name: "records/skills/devotion/fiend_2.dbr".into(),
                    level: 1,
                    enabled: 1,
                    locked: 0,
                    devotion_level: 7,
                    experience: 42_000,
                    sub_level: 0,
                    active_int: 0,
                    active_byte: 0,
                    transition: 0,
                    auto_cast_skill: "records/skills/playerclass02/firestrike1.dbr".into(),
                    auto_cast_controller: "records/controllers/devotion.dbr".into(),
                },
            ],
            masteries_allowed: 2,
            skill_reclamation_points_used: 0,
            devotion_reclamation_points_used: 0,
            item_skills: vec![],
            sub_skills: vec![],
        },
        notes: NoteList {
            version: 1,
            notes: vec!["records/notes/note01.dbr".into()],
        },
        factions: FactionList {
            version: 5,
            faction: 0,
            factions: vec![],
        },
        ui: UiSettings {
            version: 7,
            equipment_selection: 0,
            skill_window_selection: 0,
            skill_setting_valid: 1,
            weapon_skills: [
                empty_weapon(),
                empty_weapon(),
                empty_weapon(),
                empty_weapon(),
                empty_weapon(),
            ],
            slots_per_set: 1,
            skill_sets: vec![UiSkillSet {
                skill_set_id: 0,
                slots: vec![UiSlot::Skill {
                    skill: "records/skills/playerclass02/firestrike1.dbr".into(),
                    is_item_skill: 0,
                    item: String::new(),
                    equip_location: 0,
                }],
            }],
            camera_distance: 35.0,
        },
        tutorials: TutorialList {
            version: 1,
            pages: vec![1, 2],
        },
        stats: CharStats {
            version: 11,
            play_time: 1000,
            deaths: 0,
            kills: 500,
            experience_from_kills: 40_000,
            health_potions_used: 5,
            mana_potions_used: 1,
            max_level: 20,
            hits_received: 50,
            hits_inflicted: 500,
            critical_hits_inflicted: 20,
            critical_hits_received: 2,
            greatest_damage_inflicted: 999.0,
            stats_difficulty: [empty_diff(), empty_diff(), empty_diff()],
            champion_kills: 10,
            last_hit: 100.0,
            last_hit_by: 10.0,
            greatest_damage_received: 50.0,
            hero_kills: 5,
            items_crafted: 1,
            relics_crafted: 0,
            transcendent_relics_crafted: 0,
            mythical_relics_crafted: 0,
            shrines_restored: 4,
            one_shot_chests_opened: 1,
            lore_notes_collected: 1,
            survival_greatest_wave: 0,
            survival_greatest_score: 0,
            survival_defenses_built: 0,
            survival_power_ups_activated: 0,
            skill_map: vec![],
            endless_souls: 0,
            endless_essence: 0,
            difficulty_skip: 0,
            unknown1: 0,
            unknown2: 0,
            ascendant_boss_monsters_killed: 0,
            hidden_chests_opened: 0,
        },
        crucible: Some(gd_core::save::world::CrucibleTokens {
            version: 2,
            tokens_per_difficulty: [vec![], vec![], vec![]],
        }),
    }
}

#[test]
fn respec_mastery_switch_refunds_points_clears_hotbar_and_preserves_other_state() {
    let mut db = synthetic_db();
    db.expansions_detected = vec!["Ashes of Malmouth".into(), "Forgotten Gods".into()];
    let save = synthetic_save();
    let mut draft = RespecDraft::from_character(&save, &db);

    // Replace Demolitionist (2, 9 invested points) with Occultist (3) and spend 5 points there.
    draft.replace_mastery(2, Some(3), &db);
    draft
        .skill_ranks
        .insert("records/skills/playerclass03/_classtraining_class03.dbr".into(), 1);
    draft
        .skill_ranks
        .insert("records/skills/playerclass03/curse1.dbr".into(), 4);

    let preview = validate_respec(&save, &draft, &db);
    assert!(preview.valid, "issues: {:?}", preview.issues);
    assert_eq!(preview.diff.class_name_before, "Commando");
    assert_eq!(preview.diff.class_name_after, "Witchblade");
    assert_eq!(preview.diff.masteries_removed, vec!["Demolitionist"]);
    assert_eq!(preview.diff.masteries_added, vec!["Occultist"]);
    assert_eq!(preview.diff.hotbar_slots_cleared, 1);
    // Original: 4 unspent + 9 refunded from Demo - 5 spent in Occultist = 8 available
    assert_eq!(preview.budgets.available_skill_points, 8);

    let updated = apply_respec_to_save(&save, &draft, &db).expect("apply respec");
    assert_eq!(updated.header.class_id, "tagSkillClassName0103");
    assert_eq!(updated.bio.skill_points, 8);
    // Unrelated data preserved
    assert_eq!(updated.info.money, 12345);
    assert_eq!(updated.notes.notes, vec!["records/notes/note01.dbr"]);
    // Removed skill cleared from hotbar and devotion auto-cast target cleared
    assert!(matches!(
        updated.ui.skill_sets[0].slots[0],
        UiSlot::Other { .. }
    ));
    let fiend2 = updated
        .skills
        .skills
        .iter()
        .find(|s| s.name == "records/skills/devotion/fiend_2.dbr")
        .unwrap();
    assert_eq!(fiend2.auto_cast_skill, "");
    assert_eq!(fiend2.experience, 42_000);

    // Must round-trip cleanly through binary serialization
    let encoded = updated.to_bytes();
    let reparsed = CharacterSave::from_bytes(&encoded).expect("reparse edited save");
    assert_eq!(reparsed, updated);
}

#[test]
fn respec_rejects_broken_prerequisites_budget_overflow_and_devotion_affinity() {
    let mut db = synthetic_db();
    db.expansions_detected = vec!["Ashes of Malmouth".into(), "Forgotten Gods".into()];
    let save = synthetic_save();

    // 1. Remove parent skill (Cadence) while modifier (Fighting Form) still has points
    let mut bad_prereq = RespecDraft::from_character(&save, &db);
    bad_prereq
        .skill_ranks
        .remove("records/skills/playerclass01/cadence1.dbr");
    let p = validate_respec(&save, &bad_prereq, &db);
    assert!(!p.valid);
    assert!(p.issues.iter().any(|i| i.code == "missing_skill_prerequisite"));

    // 2. Drop Soldier mastery bar below tier 3 requirement (10)
    let mut bad_tier = RespecDraft::from_character(&save, &db);
    bad_tier
        .skill_ranks
        .insert("records/skills/playerclass01/_classtraining_class01.dbr".into(), 5);
    let p = validate_respec(&save, &bad_tier, &db);
    assert!(!p.valid);
    assert!(p.issues.iter().any(|i| i.code == "mastery_tier_unmet"));

    // 3. Exceed earned attribute budget
    let mut bad_attr = RespecDraft::from_character(&save, &db);
    bad_attr.physique_points += 5;
    let p = validate_respec(&save, &bad_attr, &db);
    assert!(!p.valid);
    assert!(p.issues.iter().any(|i| i.code == "attribute_budget_exceeded"));
    assert!(apply_respec_to_save(&save, &bad_attr, &db).is_err());

    // 4. Unallocate devotion star with XP preserves XP in save
    let mut unalloc_dev = RespecDraft::from_character(&save, &db);
    unalloc_dev
        .devotion_stars
        .remove("records/skills/devotion/fiend_2.dbr");
    let updated = apply_respec_to_save(&save, &unalloc_dev, &db).expect("valid devotion refund");
    assert_eq!(updated.bio.devotion_points, 2);
    let preserved = updated
        .skills
        .skills
        .iter()
        .find(|s| s.name == "records/skills/devotion/fiend_2.dbr")
        .expect("devotion xp entry preserved");
    assert_eq!(preserved.level, 0);
    assert_eq!(preserved.experience, 42_000);
    assert_eq!(preserved.devotion_level, 7);

    // 5. Removing Crossroads while Fiend is incomplete violates Chaos affinity requirement
    let mut bad_dev = RespecDraft::from_character(&save, &db);
    bad_dev.devotion_stars = BTreeSet::from(["records/skills/devotion/fiend_1.dbr".into()]);
    let p = validate_respec(&save, &bad_dev, &db);
    assert!(!p.valid);
    assert!(p.issues.iter().any(|i| i.code == "devotion_affinity_unmet"));
}

#[test]
fn backup_apply_detects_external_changes_and_restores_across_history() {
    let temp = tempfile::tempdir().expect("tempdir");
    let char_dir = temp.path().join("_TestHero");
    std::fs::create_dir_all(&char_dir).unwrap();
    let save_path = char_dir.join("player.gdc");

    let mut db = synthetic_db();
    db.expansions_detected = vec!["Ashes of Malmouth".into(), "Forgotten Gods".into()];
    let original = synthetic_save();
    let orig_bytes = original.to_bytes();
    std::fs::write(&save_path, &orig_bytes).unwrap();
    let orig_sha = sha256_hex(&orig_bytes);

    let manager = BackupManager::new(temp.path().join("backups"), 3).with_game_running_check(false);

    // External modification must block Apply
    let mut external_edit = original.clone();
    external_edit.info.money = 99999;
    std::fs::write(&save_path, external_edit.to_bytes()).unwrap();
    let err = manager
        .apply_save_with_backup(&save_path, &orig_sha, &original, "should fail")
        .unwrap_err();
    assert!(matches!(err, GdError::SourceModifiedExternally { .. }));

    // Reset to original and apply two sequential respecs
    std::fs::write(&save_path, &orig_bytes).unwrap();
    let mut d1 = RespecDraft::from_character(&original, &db);
    d1.physique_points += 2;
    let s1 = apply_respec_to_save(&original, &d1, &db).unwrap();
    let (b1, sha1) = manager
        .apply_save_with_backup(&save_path, &orig_sha, &s1, "Respec 1")
        .expect("apply 1");
    assert_eq!(b1.original_sha256, orig_sha);

    let mut d2 = RespecDraft::from_character(&s1, &db);
    d2.replace_mastery(2, Some(3), &db);
    let s2 = apply_respec_to_save(&s1, &d2, &db).unwrap();
    let (_b2, sha2) = manager
        .apply_save_with_backup(&save_path, &sha1, &s2, "Respec 2")
        .expect("apply 2");

    let history = manager.list_backups(&save_path).unwrap();
    assert_eq!(history.len(), 2);

    // Restore original snapshot b1; current s2 should be backed up first
    let (pre_restore, restored_sha) = manager
        .restore_backup(&save_path, &sha2, &b1.id)
        .expect("restore original");
    assert_eq!(pre_restore.original_sha256, sha2);
    assert_eq!(restored_sha, orig_sha);
    verify_source_unchanged(&save_path, &orig_sha).expect("file restored byte-for-byte");

    // History now has 3 snapshots (retention=3)
    assert_eq!(manager.list_backups(&save_path).unwrap().len(), 3);

    // Rename character safely (updates header.name and renames _TestHero -> _RenamedHero)
    let (pre_rename_backup, renamed_path, renamed_sha) = manager
        .rename_character_with_backup(&save_path, &orig_sha, "RenamedHero")
        .expect("rename character");
    assert_eq!(pre_rename_backup.original_sha256, orig_sha);
    assert!(!save_path.exists());
    assert!(renamed_path.exists());
    assert!(renamed_path.to_string_lossy().contains("_RenamedHero"));
    let renamed = CharacterSave::from_file(&renamed_path).expect("read renamed save");
    assert_eq!(renamed.header.name, "RenamedHero");
    verify_source_unchanged(&renamed_path, &renamed_sha).expect("renamed sha matches");
}

#[test]
fn load_real_local_grim_dawn_database_and_validate_copied_save() {
    let installs = detect_game_install_dirs();
    if installs.is_empty() {
        eprintln!("Skipping local Grim Dawn DB test: no local install detected");
        return;
    }

    let db = GameDatabase::load_from_game_dir(&installs[0]).expect("load Grim Dawn database");
    println!(
        "Loaded Grim Dawn DB from {:?}: expansions={:?}, masteries={}, constellations={}, class_names={}",
        installs[0],
        db.expansions_detected,
        db.masteries.len(),
        db.constellations.len(),
        db.class_names.len()
    );
    for m in &db.masteries {
        println!(
            "  Mastery {:02}: {} ({} skills, bar={})",
            m.index,
            m.name,
            m.skills.len(),
            m.mastery_bar_skill_id
        );
    }
    if let Some(demo) = db.mastery_by_index(2) {
        let positioned = demo.skills.iter().filter(|s| s.pos_x != 0 || s.pos_y != 0).count();
        let with_deps = demo.skills.iter().filter(|s| !s.dependencies.is_empty()).count();
        println!(
            "Demolitionist layout check: positioned={}/{}, with_deps={}",
            positioned,
            demo.skills.len(),
            with_deps
        );
        for s in demo.skills.iter().take(8) {
            println!(
                "    {} tier={} req={} max={} pos=({},{}) deps={:?}",
                s.name, s.tier, s.required_mastery_points, s.max_level, s.pos_x, s.pos_y, s.dependencies
            );
        }
    }
    assert!(db.masteries.len() >= 6, "expected at least base game masteries");
    assert!(db.constellations.len() >= 50, "expected devotion constellations");

    let save_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".local-save-feasibility-40f42c34")
        .join("player.gdc");
    if save_path.exists() {
        let save = CharacterSave::from_file(&save_path).expect("load copied save");
        let draft = RespecDraft::from_character(&save, &db);
        let preview = validate_respec(&save, &draft, &db);
        println!(
            "Real character '{}' class='{}' budgets={:?} affinities={:?} issues={:?}",
            save.header.name,
            preview.diff.class_name_before,
            preview.budgets,
            preview.affinities,
            preview.issues
        );
        assert!(
            preview.valid,
            "Unmodified character should validate cleanly: {:?}",
            preview.issues
        );
        assert_eq!(preview.diff.class_name_before, "Purifier");
    }

    let roots = discover_save_roots();
    println!("Discovered save roots: {:?}", roots);
    for root in &roots {
        let chars = scan_characters(&root.path, SaveSourceKind::SteamCloud).unwrap_or_default();
        println!("  {} -> {} readable characters", root.label, chars.len());
    }
}

#[test]
fn shared_stash_roundtrip_and_inventory_craft_transfer_remove() {
    use gd_core::inventory::{
        ContainerRef, CraftItemRequest, build_character_inventory_view, build_shared_stash_view,
        craft_item_into_container, remove_item_from_container, transfer_item_between_containers,
    };
    use gd_core::reference::{ItemEntry, ReferenceDatabase, StatBlock};
    use gd_core::save::items::{EquippedContainer, EquippedItem, InventorySack, ItemBase, StashPage};
    use gd_core::save::SharedStash;

    let temp = tempfile::tempdir().expect("tempdir");
    let mgr = BackupManager::new(temp.path().join("backups"), 5).with_game_running_check(false);

    let ref_db = ReferenceDatabase {
        schema_version: 2,
        fingerprint: "test".into(),
        items: vec![
            ItemEntry {
                id: "records/items/gearweapons/swords1h/a01_sword001.dbr".into(),
                name: "Iron Sword".into(),
                slot: "Weapon 1H".into(),
                rarity: "Rare".into(),
                level_req: 10,
                physique_req: 0,
                cunning_req: 0,
                spirit_req: 0,
                set_id: None,
                set_name: None,
                granted_skill: None,
                description: String::new(),
                bitmap_path: None,
                icon_data_url: None,
                stats: StatBlock::default(),
            },
            ItemEntry {
                id: "records/items/gearaccessories/rings/a01_ring001.dbr".into(),
                name: "Silver Ring".into(),
                slot: "Ring".into(),
                rarity: "Epic".into(),
                level_req: 15,
                physique_req: 0,
                cunning_req: 0,
                spirit_req: 0,
                set_id: None,
                set_name: None,
                granted_skill: None,
                description: String::new(),
                bitmap_path: None,
                icon_data_url: None,
                stats: StatBlock::default(),
            },
        ],
        monsters: vec![],
        sr_monsters: vec![],
        sr_scaling: vec![],
        pets: vec![],
        shrines: vec![],
        affix_names: BTreeMap::from([
            ("records/items/lootaffixes/prefix/a01_prefix.dbr".into(), "Searing".into()),
            ("records/items/lootaffixes/suffix/a01_suffix.dbr".into(), "of Alacrity".into()),
        ]),
    };

    let empty_eq_item = || EquippedItem {
        base: ItemBase {
            item_id: String::new(),
            prefix_id: String::new(),
            suffix_id: String::new(),
            modifier_id: String::new(),
            transmute_id: String::new(),
            seed: 0,
            relic_id: String::new(),
            relic_bonus_id: String::new(),
            relic_seed: 0,
            enchantment_id: String::new(),
            enchantment_level: 0,
            enchantment_seed: 0,
            ascendant_id: String::new(),
            ascendant_2h_id: String::new(),
            var1: 0,
            stack_count: 0,
            rerolls_used: 0,
            affix_rerolls_used: 0,
        },
        attached: 0,
    };

    let make_char = |name: &str, hardcore: u8| {
        let mut s = synthetic_save();
        s.header.name = name.into();
        s.header.hardcore = hardcore;
        s.inventory.flag = 1;
        s.inventory.sacks = vec![InventorySack {
            temp_bool: 0,
            items: vec![],
        }];
        s.inventory.equipment = Some(EquippedContainer {
            use_alternate: 0,
            equipment: (0..12).map(|_| empty_eq_item()).collect(),
            alternate1: 0,
            weapon1: (0..2).map(|_| empty_eq_item()).collect(),
            alternate2: 0,
            weapon2: (0..2).map(|_| empty_eq_item()).collect(),
        });
        s.stash.pages = vec![StashPage {
            width: 10,
            height: 18,
            items: vec![],
            border_index: 0,
            border_color_index: 0,
            symbol_index: 0,
            symbol_color_index: 0,
            button_name: String::new(),
        }];
        s
    };

    let sc_path = temp.path().join("_SoftHero").join("player.gdc");
    let hc_path = temp.path().join("_HardHero").join("player.gdc");
    std::fs::create_dir_all(sc_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(hc_path.parent().unwrap()).unwrap();
    std::fs::write(&sc_path, make_char("SoftHero", 0).to_bytes()).unwrap();
    std::fs::write(&hc_path, make_char("HardHero", 1).to_bytes()).unwrap();

    let sc_bag = ContainerRef::CharacterBag {
        save_path: sc_path.clone(),
        sack_index: 0,
    };
    let sc_stash = ContainerRef::CharacterStash {
        save_path: sc_path.clone(),
        page_index: 0,
    };
    let hc_stash = ContainerRef::CharacterStash {
        save_path: hc_path.clone(),
        page_index: 0,
    };
    let shared_hc = ContainerRef::SharedStash {
        stash_path: temp.path().join("transfer.gsh"),
        page_index: 0,
    };

    let craft1 = craft_item_into_container(
        &sc_bag,
        &CraftItemRequest {
            item_id: "records/items/gearweapons/swords1h/a01_sword001.dbr".into(),
            prefix_id: Some("records/items/lootaffixes/prefix/a01_prefix.dbr".into()),
            suffix_id: Some("records/items/lootaffixes/suffix/a01_suffix.dbr".into()),
            component_id: None,
            augment_id: None,
            stack_count: 1,
            seed: Some(12345),
        },
        &ref_db,
        None,
        &mgr,
    )
    .expect("craft sword");
    assert_eq!((craft1.placed_x, craft1.placed_y), (Some(0), Some(0)));

    let craft2 = craft_item_into_container(
        &sc_bag,
        &CraftItemRequest {
            item_id: "records/items/gearaccessories/rings/a01_ring001.dbr".into(),
            prefix_id: None,
            suffix_id: None,
            component_id: None,
            augment_id: None,
            stack_count: 1,
            seed: Some(67890),
        },
        &ref_db,
        None,
        &mgr,
    )
    .expect("craft ring avoiding sword");
    assert_eq!((craft2.placed_x, craft2.placed_y), (Some(0), Some(3)));

    let sc_view = build_character_inventory_view(&sc_path, &ref_db, None).expect("sc view");
    assert_eq!(sc_view.bags[0].items.len(), 2);
    assert_eq!(sc_view.bags[0].items[0].display_name, "Searing Iron Sword of Alacrity");

    transfer_item_between_containers(&sc_bag, 0, &sc_stash, &ref_db, None, &mgr)
        .expect("bag -> personal stash");
    transfer_item_between_containers(&sc_stash, 0, &hc_stash, &ref_db, None, &mgr)
        .expect("softcore personal stash -> hardcore personal stash");
    transfer_item_between_containers(&hc_stash, 0, &shared_hc, &ref_db, None, &mgr)
        .expect("hardcore personal stash -> hardcore shared transfer stash");

    let shared_view =
        build_shared_stash_view(&temp.path().join("transfer.gsh"), &ref_db, None).expect("shared view");
    assert!(shared_view.exists);
    assert!(shared_view.hardcore);
    assert_eq!(shared_view.pages[0].items.len(), 1);
    assert_eq!(
        shared_view.pages[0].items[0].display_name,
        "Searing Iron Sword of Alacrity"
    );

    let raw_gst = std::fs::read(temp.path().join("transfer.gsh")).unwrap();
    let reparsed = SharedStash::from_bytes(&raw_gst).expect("reparse shared stash");
    assert_eq!(reparsed.to_bytes(), raw_gst);

    remove_item_from_container(&shared_hc, 0, &mgr).expect("remove from shared stash");
    let after_rm =
        build_shared_stash_view(&temp.path().join("transfer.gsh"), &ref_db, None).expect("after rm");
    assert_eq!(after_rm.pages[0].items.len(), 0);

    for root in discover_save_roots() {
        let Some(base) = root.path.parent() else {
            continue;
        };
        for name in ["transfer.gst", "transfer.gsh", "transfer.dst"] {
            let candidate = base.join(name);
            if candidate.is_file() {
                let bytes = std::fs::read(&candidate).unwrap();
                let parsed = SharedStash::from_bytes(&bytes).expect("parse real transfer stash");
                assert_eq!(parsed.to_bytes(), bytes, "bit-exact round-trip for {:?}", candidate);
            }
        }
    }
}

#[test]
fn list_and_extract_local_soundtrack_ogg() {
    let installs = detect_game_install_dirs();
    if installs.is_empty() {
        return;
    }
    let tracks = gd_core::music::list_music_tracks(&installs[0]).expect("list music tracks");
    assert!(!tracks.is_empty(), "expected local soundtrack tracks");
    let sample = tracks
        .iter()
        .find(|t| t.title.eq_ignore_ascii_case("Devil's Crossing"))
        .unwrap_or(&tracks[0]);
    let bytes = gd_core::music::extract_music_track_bytes(
        &installs[0],
        &sample.arc_rel,
        &sample.entry_name,
    )
    .expect("extract sample track");
    assert_eq!(&bytes[..4], b"OggS", "extracted track must start with OggS magic");
    println!(
        "Soundtrack verified: {} tracks listed; '{}' extracted ({} bytes, valid OggS)",
        tracks.len(),
        sample.title,
        bytes.len()
    );
}

#[test]
fn transmog_apply_and_real_transmutes_parse() {
    use gd_core::save::items::{EquippedContainer, EquippedItem, ItemBase};
    use gd_core::transmog::{apply_transmogs_with_backup, parse_transmutes_bytes};

    let temp = tempfile::tempdir().expect("tempdir");
    let mgr = BackupManager::new(temp.path().join("backups"), 5).with_game_running_check(false);
    let save_path = temp.path().join("_TransmogHero").join("player.gdc");
    std::fs::create_dir_all(save_path.parent().unwrap()).unwrap();

    let empty_eq = || EquippedItem {
        base: ItemBase {
            item_id: String::new(),
            prefix_id: String::new(),
            suffix_id: String::new(),
            modifier_id: String::new(),
            transmute_id: String::new(),
            seed: 0,
            relic_id: String::new(),
            relic_bonus_id: String::new(),
            relic_seed: 0,
            enchantment_id: String::new(),
            enchantment_level: 0,
            enchantment_seed: 0,
            ascendant_id: String::new(),
            ascendant_2h_id: String::new(),
            var1: 0,
            stack_count: 0,
            rerolls_used: 0,
            affix_rerolls_used: 0,
        },
        attached: 0,
    };

    let mut save = synthetic_save();
    save.inventory.flag = 1;
    let mut eq_slots: Vec<EquippedItem> = (0..12).map(|_| empty_eq()).collect();
    eq_slots[0].base.item_id = "records/items/gearhead/a01_head001.dbr".into();
    save.inventory.equipment = Some(EquippedContainer {
        use_alternate: 0,
        equipment: eq_slots,
        alternate1: 0,
        weapon1: (0..2).map(|_| empty_eq()).collect(),
        alternate2: 0,
        weapon2: (0..2).map(|_| empty_eq()).collect(),
    });
    let orig_bytes = save.to_bytes();
    std::fs::write(&save_path, &orig_bytes).unwrap();
    let orig_sha = sha256_hex(&orig_bytes);

    let changes = BTreeMap::from([(
        "Head".to_string(),
        Some("records/items/gearhead/d001_head.dbr".to_string()),
    )]);
    let (_, sha1) = apply_transmogs_with_backup(&save_path, &orig_sha, &changes, &mgr)
        .expect("apply locked transmog");
    let updated = CharacterSave::from_file(&save_path).expect("reload transmogged save");
    assert_eq!(
        updated.inventory.equipment.as_ref().unwrap().equipment[0]
            .base
            .transmute_id,
        "records/items/gearhead/d001_head.dbr"
    );

    let clear = BTreeMap::from([("Head".to_string(), None)]);
    apply_transmogs_with_backup(&save_path, &sha1, &clear, &mgr).expect("clear transmog");
    let cleared = CharacterSave::from_file(&save_path).expect("reload cleared save");
    assert_eq!(
        cleared.inventory.equipment.as_ref().unwrap().equipment[0]
            .base
            .transmute_id,
        ""
    );

    for root in discover_save_roots() {
        let Some(base) = root.path.parent() else {
            continue;
        };
        let p = base.join("transmutes.gst");
        if p.is_file() {
            let raw = std::fs::read(&p).unwrap();
            let unlocked = parse_transmutes_bytes(&raw).expect("parse real transmutes.gst");
            assert!(!unlocked.is_empty(), "expected unlocked illusions in transmutes.gst");
            println!("Parsed {} unlocked illusions from {:?}", unlocked.len(), p);
        }
    }
}

#[test]
fn speculative_build_planner_budgets_and_component_stats() {
    use gd_core::calc::{BuildInput, Difficulty, calculate_build};
    use gd_core::reference::{ItemEntry, ReferenceDatabase, StatBlock};
    use gd_core::respec::validate_speculative_draft;

    let mut db = synthetic_db();
    db.expansions_detected = vec!["Ashes of Malmouth".into(), "Forgotten Gods".into()];
    let draft = RespecDraft {
        selected_masteries: vec![1, 2],
        skill_ranks: BTreeMap::from([
            ("records/skills/playerclass01/_classtraining_class01.dbr".into(), 50),
            ("records/skills/playerclass01/cadence1.dbr".into(), 16),
            ("records/skills/playerclass01/cadence2.dbr".into(), 12),
        ]),
        devotion_stars: BTreeSet::from(["records/skills/devotion/crossroads_chaos.dbr".into()]),
        physique_points: 60,
        cunning_points: 30,
        spirit_points: 17,
    };

    let preview = validate_speculative_draft(100, &draft, &db);
    assert!(preview.valid, "issues: {:?}", preview.issues);
    assert_eq!(preview.budgets.earned_skill_points, 248);
    assert_eq!(preview.budgets.earned_attribute_points, 107);
    assert_eq!(preview.budgets.available_attribute_points, 0);
    assert_eq!(preview.budgets.earned_devotion_points, 55);
    assert_eq!(preview.diff.class_name_after, "Commando");

    let mut head_stats = StatBlock {
        armor: 900,
        ..StatBlock::default()
    };
    head_stats.resistances.insert("Fire".into(), 30);

    let mut comp_stats = StatBlock {
        armor: 100,
        ..StatBlock::default()
    };
    comp_stats.resistances.insert("Fire".into(), 20);
    comp_stats.damage_bonuses_pct.insert("Fire".into(), 25.0);

    let mut aug_stats = StatBlock::default();
    aug_stats.resistances.insert("Fire".into(), 15);

    let ref_db = ReferenceDatabase {
        schema_version: 2,
        fingerprint: "test".into(),
        items: vec![
            ItemEntry {
                id: "records/items/gearhead/test_helm.dbr".into(),
                name: "Test Helm".into(),
                slot: "Head".into(),
                rarity: "Legendary".into(),
                level_req: 94,
                physique_req: 0,
                cunning_req: 0,
                spirit_req: 0,
                set_id: None,
                set_name: None,
                granted_skill: None,
                description: String::new(),
                bitmap_path: None,
                icon_data_url: None,
                stats: head_stats,
            },
            ItemEntry {
                id: "records/items/materia/test_comp.dbr".into(),
                name: "Test Component".into(),
                slot: "Component".into(),
                rarity: "Common".into(),
                level_req: 1,
                physique_req: 0,
                cunning_req: 0,
                spirit_req: 0,
                set_id: None,
                set_name: None,
                granted_skill: None,
                description: String::new(),
                bitmap_path: None,
                icon_data_url: None,
                stats: comp_stats,
            },
            ItemEntry {
                id: "records/items/enchantments/test_aug.dbr".into(),
                name: "Test Augment".into(),
                slot: "Augment".into(),
                rarity: "Rare".into(),
                level_req: 70,
                physique_req: 0,
                cunning_req: 0,
                spirit_req: 0,
                set_id: None,
                set_name: None,
                granted_skill: None,
                description: String::new(),
                bitmap_path: None,
                icon_data_url: None,
                stats: aug_stats,
            },
        ],
        monsters: vec![],
        sr_monsters: vec![],
        sr_scaling: vec![],
        pets: vec![],
        shrines: vec![],
        affix_names: BTreeMap::new(),
    };

    let input = BuildInput {
        level: 100,
        difficulty: Difficulty::Ultimate,
        draft,
        equipped_items: BTreeMap::from([("Head".into(), "records/items/gearhead/test_helm.dbr".into())]),
        slot_components: BTreeMap::from([("Head".into(), "records/items/materia/test_comp.dbr".into())]),
        slot_augments: BTreeMap::from([("Head".into(), "records/items/enchantments/test_aug.dbr".into())]),
    };

    let sheet = calculate_build(&input, &db, &ref_db);
    assert_eq!(sheet.total_armor, 1000);
    let fire = sheet.resistances.iter().find(|r| r.name == "Fire").unwrap();
    // 30 (helm) + 20 (comp) + 15 (aug) - 50 (Ultimate penalty) = 15%
    assert_eq!(fire.effective, 15);
    assert_eq!(sheet.equipped_summaries["Head"].component_name.as_deref(), Some("Test Component"));
    assert_eq!(sheet.equipped_summaries["Head"].augment_name.as_deref(), Some("Test Augment"));

    let shared = gd_core::calc::SharedBuild {
        title: "Fire Commando".into(),
        input: input.clone(),
    };
    let code = gd_core::calc::encode_build_share_code(&shared).expect("encode share code");
    assert!(code.starts_with("GDT1:"));
    let wrapped = format!("  {}\n  {} ", &code[..20], &code[20..]);
    let decoded = gd_core::calc::decode_build_share_code(&wrapped).expect("decode wrapped share code");
    assert_eq!(decoded, shared);
    assert!(gd_core::calc::decode_build_share_code("GDT1:not_valid_zlib!!!").is_err());
    println!("Build share code round-trip OK ({} chars): {}", code.len(), code);
}

#[test]
fn create_clone_and_spawn_character_from_build() {
    use gd_core::calc::{BuildInput, Difficulty};
    use gd_core::character_ops::{
        CloneCharacterRequest, CreateCharacterRequest, CreateFromBuildRequest, clone_character,
        create_character_from_build, create_new_character,
    };

    let temp = tempfile::tempdir().expect("tempdir");
    let save_root = temp.path().join("main");
    std::fs::create_dir_all(&save_root).unwrap();
    let mgr = BackupManager::new(temp.path().join("backups"), 5).with_game_running_check(false);
    let mut db = synthetic_db();
    db.expansions_detected = vec!["Ashes of Malmouth".into(), "Forgotten Gods".into()];

    let created_path = create_new_character(
        &save_root,
        &CreateCharacterRequest {
            name: "FreshHero".into(),
            is_male: false,
            hardcore: false,
            level: 1,
        },
        &db,
        &mgr,
    )
    .expect("create new character");
    let created = CharacterSave::from_file(&created_path).expect("parse created save");
    assert_eq!(created.header.name, "FreshHero");
    assert_eq!(created.header.sex, 0);
    assert_eq!(created.header.hardcore, 0);
    assert_eq!(created.header.level, 1);

    let world_marker = created_path.parent().unwrap().join("levels_world001.map").join("test.dat");
    std::fs::create_dir_all(world_marker.parent().unwrap()).unwrap();
    std::fs::write(&world_marker, b"mapdata").unwrap();

    let cloned_path = clone_character(
        &CloneCharacterRequest {
            source_save_path: created_path.clone(),
            new_name: "HardcoreClone".into(),
            hardcore: Some(true),
            is_male: Some(true),
            copy_world_progress: true,
        },
        &mgr,
    )
    .expect("clone character");
    let cloned = CharacterSave::from_file(&cloned_path).expect("parse cloned save");
    assert_eq!(cloned.header.name, "HardcoreClone");
    assert_eq!(cloned.header.hardcore, 1);
    assert_eq!(cloned.header.sex, 1);
    assert_ne!(cloned.uid, created.uid, "cloned character must have a fresh UID");
    assert!(cloned_path.parent().unwrap().join("levels_world001.map").join("test.dat").is_file());

    let build = BuildInput {
        level: 100,
        difficulty: Difficulty::Ultimate,
        draft: RespecDraft {
            selected_masteries: vec![1, 2],
            skill_ranks: BTreeMap::from([
                ("records/skills/playerclass01/_classtraining_class01.dbr".into(), 50),
                ("records/skills/playerclass01/cadence1.dbr".into(), 16),
                ("records/skills/playerclass02/_classtraining_class02.dbr".into(), 10),
            ]),
            devotion_stars: BTreeSet::from(["records/skills/devotion/crossroads_chaos.dbr".into()]),
            physique_points: 50,
            cunning_points: 30,
            spirit_points: 20,
        },
        equipped_items: BTreeMap::from([
            ("Head".into(), "records/items/gearhead/test_helm.dbr".into()),
            ("Main Hand".into(), "records/items/gearweapons/swords1h/test_sword.dbr".into()),
        ]),
        slot_components: BTreeMap::from([(
            "Head".into(),
            "records/items/materia/test_comp.dbr".into(),
        )]),
        slot_augments: BTreeMap::new(),
    };

    let from_build_path = create_character_from_build(
        &save_root,
        &CreateFromBuildRequest {
            name: "SpecHero".into(),
            is_male: true,
            hardcore: false,
            build,
        },
        &db,
        &mgr,
    )
    .expect("create character from build");
    let spec_save = CharacterSave::from_file(&from_build_path).expect("parse build save");
    assert_eq!(spec_save.header.name, "SpecHero");
    assert_eq!(spec_save.header.level, 100);
    assert_eq!(spec_save.header.class_id, "tagSkillClassName0102");
    assert_eq!(spec_save.info.difficulty, 2);
    let eq = spec_save.inventory.equipment.as_ref().unwrap();
    assert_eq!(eq.equipment[0].base.item_id, "records/items/gearhead/test_helm.dbr");
    assert_eq!(eq.equipment[0].base.relic_id, "records/items/materia/test_comp.dbr");
    assert_eq!(eq.weapon1[0].base.item_id, "records/items/gearweapons/swords1h/test_sword.dbr");
}

#[test]
fn collections_currency_factions_and_cross_char_search() {
    use gd_core::character_ops::{
        CreateCharacterRequest, create_new_character, update_character_currency,
    };
    use gd_core::collections::{
        FormulasFile, TransmutesFile, set_blueprint_unlocked_with_backup,
        set_illusion_unlocked_with_backup, unlock_all_blueprints_with_backup,
        unlock_all_illusions_with_backup,
    };
    use gd_core::discovery::sha256_hex;
    use gd_core::factions::{
        FactionStandingUpdate, apply_faction_updates_with_backup, get_character_factions,
    };
    use gd_core::inventory::{
        ContainerRef, CraftItemRequest, craft_item_into_container, search_all_inventories,
    };
    use gd_core::reference::{ItemEntry, ReferenceDatabase, StatBlock};

    let tmp = tempfile::tempdir().expect("tempdir");
    let save_base = tmp.path().join("save");
    let save_root = save_base.join("main");
    std::fs::create_dir_all(&save_root).unwrap();
    let mgr = BackupManager::new(tmp.path().join("backups"), 5);

    let mut db = synthetic_db();
    db.expansions_detected = vec!["Ashes of Malmouth".into(), "Forgotten Gods".into()];
    let ref_db = ReferenceDatabase {
        schema_version: 2,
        fingerprint: "test".into(),
        items: vec![
            ItemEntry {
                id: "records/items/crafting/blueprints/relic/craft_relic_test.dbr".into(),
                name: "Blueprint: Test Relic".into(),
                slot: "Blueprint".into(),
                rarity: "Epic".into(),
                level_req: 35,
                physique_req: 0,
                cunning_req: 0,
                spirit_req: 0,
                set_id: None,
                set_name: None,
                granted_skill: None,
                description: String::new(),
                bitmap_path: None,
                icon_data_url: None,
                stats: StatBlock::default(),
            },
            ItemEntry {
                id: "records/items/gearhead/test_helm.dbr".into(),
                name: "Helm of the Asterkarn".into(),
                slot: "Head".into(),
                rarity: "Legendary".into(),
                level_req: 94,
                physique_req: 0,
                cunning_req: 0,
                spirit_req: 0,
                set_id: None,
                set_name: None,
                granted_skill: None,
                description: String::new(),
                bitmap_path: None,
                icon_data_url: None,
                stats: StatBlock::default(),
            },
        ],
        monsters: vec![],
        sr_monsters: vec![],
        sr_scaling: vec![],
        pets: vec![],
        shrines: vec![],
        affix_names: BTreeMap::new(),
    };

    let count_bp = set_blueprint_unlocked_with_backup(
        &save_root,
        false,
        "records/items/crafting/blueprints/relic/craft_relic_test.dbr",
        true,
        7,
        &mgr,
    )
    .expect("unlock single blueprint");
    assert_eq!(count_bp, 1);
    let fbytes = std::fs::read(save_base.join("formulas.gst")).unwrap();
    let parsed_f = FormulasFile::from_bytes(&fbytes).expect("reparse formulas.gst");
    assert_eq!(parsed_f.entries.len(), 1);
    assert_eq!(parsed_f.to_bytes(), fbytes, "FormulasFile round-trip must be bit-exact");

    let added_bp = unlock_all_blueprints_with_backup(&save_root, true, &ref_db, 7, &mgr)
        .expect("unlock all hc blueprints");
    assert_eq!(added_bp, 1);

    let count_ill = set_illusion_unlocked_with_backup(
        &save_root,
        false,
        "records/items/gearhead/test_helm.dbr",
        "Head",
        true,
        7,
        &mgr,
    )
    .expect("unlock single illusion");
    assert_eq!(count_ill, 1);
    let tbytes = std::fs::read(save_base.join("transmutes.gst")).unwrap();
    let parsed_t = TransmutesFile::from_bytes(&tbytes).expect("reparse transmutes.gst");
    assert!(parsed_t.unlocked_set().contains("records/items/gearhead/test_helm.dbr"));

    let added_ill = unlock_all_illusions_with_backup(&save_root, true, &ref_db, 7, &mgr)
        .expect("unlock all hc illusions");
    assert_eq!(added_ill, 1);

    let char_path = create_new_character(
        &save_root,
        &CreateCharacterRequest {
            name: "Merchant".into(),
            is_male: true,
            hardcore: false,
            level: 50,
        },
        &db,
        &mgr,
    )
    .expect("create character");

    let sha1 = sha256_hex(&std::fs::read(&char_path).unwrap());
    let (_bk1, sha2) =
        update_character_currency(&char_path, &sha1, 1_250_000, Some(77), &mgr)
            .expect("update iron bits");
    let after_money = CharacterSave::from_file(&char_path).unwrap();
    assert_eq!(after_money.info.money, 1_250_000);
    assert_eq!(after_money.info.tributes, 77);

    let factions = get_character_factions(&after_money);
    assert!(!factions.is_empty());
    let (_bk2, _sha3) = apply_faction_updates_with_backup(
        &char_path,
        &sha2,
        &[
            FactionStandingUpdate { index: 1, value: 25_000 },
            FactionStandingUpdate { index: 2, value: -20_000 },
        ],
        &mgr,
    )
    .expect("update factions");
    let after_factions = CharacterSave::from_file(&char_path).unwrap();
    assert_eq!(after_factions.factions.factions[1].value, 25_000.0);
    assert_eq!(after_factions.factions.factions[1].unlocked, 1);
    assert_eq!(after_factions.factions.factions[2].value, -20_000.0);

    let _ = craft_item_into_container(
        &ContainerRef::CharacterBag {
            save_path: char_path.clone(),
            sack_index: 0,
        },
        &CraftItemRequest {
            item_id: "records/items/gearhead/test_helm.dbr".into(),
            prefix_id: None,
            suffix_id: None,
            component_id: None,
            augment_id: None,
            stack_count: 1,
            seed: None,
        },
        &ref_db,
        None,
        &mgr,
    )
    .expect("craft helm into bag");

    let search = search_all_inventories(&save_root, "Asterkarn", None, None, 50, &ref_db, None);
    assert_eq!(search.characters_scanned, 1);
    assert_eq!(search.total_matches, 1);
    assert_eq!(search.hits[0].owner_name, "Merchant");
    assert_eq!(search.hits[0].location_label, "Main Backpack");
}

#[test]
fn corrupted_saves_and_collections_degrade_gracefully() {
    use gd_core::collections::{query_blueprints_collection, query_illusions_collection};
    use gd_core::discovery::{SaveSourceKind, scan_characters};
    use gd_core::inventory::search_all_inventories;
    use gd_core::reference::ReferenceDatabase;

    let tmp = tempfile::tempdir().expect("tempdir");
    let save_base = tmp.path().join("save");
    let save_root = save_base.join("main");
    let broken_char_dir = save_root.join("_CorruptHero");
    std::fs::create_dir_all(&broken_char_dir).unwrap();
    std::fs::write(broken_char_dir.join("player.gdc"), b"not a valid grim dawn save").unwrap();
    std::fs::write(save_base.join("formulas.gst"), b"corrupt formulas").unwrap();
    std::fs::write(save_base.join("transmutes.gst"), b"corrupt transmutes").unwrap();

    let scanned = scan_characters(&save_root, SaveSourceKind::Custom).expect("scan_characters");
    assert_eq!(scanned.len(), 1);
    assert_eq!(scanned[0].name, "CorruptHero");
    assert!(scanned[0].parse_error.is_some());

    let empty_ref = ReferenceDatabase {
        schema_version: 2,
        fingerprint: "test".into(),
        items: vec![],
        monsters: vec![],
        sr_monsters: vec![],
        sr_scaling: vec![],
        pets: vec![],
        shrines: vec![],
        affix_names: BTreeMap::new(),
    };

    let bp = query_blueprints_collection(&save_root, false, "", None, None, 20, 0, &empty_ref, None)
        .expect("corrupt formulas.gst should degrade with warning");
    assert!(bp.parse_warning.is_some());

    let ill = query_illusions_collection(&save_root, false, None, "", None, None, 20, 0, &empty_ref, None)
        .expect("corrupt transmutes.gst should degrade with warning");
    assert!(ill.parse_warning.is_some());

    let search = search_all_inventories(&save_root, "", None, None, 50, &empty_ref, None);
    assert_eq!(search.characters_scanned, 0);
    assert_eq!(search.skipped_files.len(), 1);
    assert!(search.skipped_files[0].contains("_CorruptHero"));
}
