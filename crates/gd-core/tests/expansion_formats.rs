use gd_core::save::CharacterSave;
use gd_core::save::header::{
    CharBio, CharHeader, CharInfo, EXPANSION_ASHES_OF_MALMOUTH, EXPANSION_FANGS_OF_ASTERKARN,
    EXPANSION_FORGOTTEN_GODS, EXPANSION_VANILLA, Uid,
};
use gd_core::save::items::{
    CharInventory, CharStash, EquippedContainer, EquippedItem, InventoryItem, InventorySack,
    ItemBase, StashItem, StashPage,
};
use gd_core::save::skills::{CharSkill, SkillList, SubSkill};
use gd_core::save::ui_stats::{CharStats, DifficultyStats, SkillMapEntry, UiSettings, UiSkillSet, UiSlot, UiWeaponSkill};
use gd_core::save::world::{
    CrucibleTokens, FactionList, MarkerList, NoteList, RespawnList, ShrineList, TeleportList,
    TutorialList,
};

fn sample_item() -> ItemBase {
    ItemBase {
        item_id: "records/items/gearhead/a01_head01.dbr".into(),
        prefix_id: String::new(),
        suffix_id: String::new(),
        modifier_id: String::new(),
        transmute_id: String::new(),
        seed: 42,
        relic_id: String::new(),
        relic_bonus_id: String::new(),
        relic_seed: 0,
        enchantment_id: String::new(),
        enchantment_level: 0,
        enchantment_seed: 0,
        ascendant_id: "records/items/ascendant/asc01.dbr".into(),
        ascendant_2h_id: String::new(),
        var1: 0,
        stack_count: 1,
        rerolls_used: 2,
        affix_rerolls_used: 1,
    }
}

fn build_save_for_expansion(
    file_version: u32,
    header_version: u32,
    expansion_status: u8,
    info_version: u32,
    inv_version: u32,
    stash_version: u32,
    skills_version: u32,
    ui_version: u32,
    stats_version: u32,
) -> CharacterSave {
    let uid = Uid([7; 16]);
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

    let mut item = sample_item();
    if inv_version < 8 {
        item.ascendant_id.clear();
        item.rerolls_used = 0;
    }
    if inv_version < 11 {
        item.affix_rerolls_used = 0;
    }

    let mut stash_item = sample_item();
    if stash_version < 8 {
        stash_item.ascendant_id.clear();
        stash_item.rerolls_used = 0;
    }
    if stash_version < 11 {
        stash_item.affix_rerolls_used = 0;
    }

    let slots_per_set = match ui_version {
        7 => 4,
        6 => 47,
        5 => 46,
        _ => 36,
    };

    CharacterSave {
        key_seed: 0x00ab_cdef,
        header: CharHeader {
            version: header_version,
            name: format!("Hero_v{file_version}_exp{expansion_status}"),
            sex: 1,
            class_id: "tagSkillClassName01".into(),
            level: 50,
            hardcore: 0,
            expansion_status: if header_version >= 2 { expansion_status } else { 0 },
        },
        version: file_version,
        uid: uid.clone(),
        info: CharInfo {
            version: info_version,
            is_in_main_quest: 1,
            has_been_in_game: 1,
            difficulty: 0,
            greatest_campaign_difficulty: 2,
            money: 10_000,
            greatest_crucible_difficulty: if info_version >= 4 { 1 } else { 0 },
            tributes: if info_version >= 4 { 25 } else { 0 },
            compass_state: 3,
            loot_mode: if info_version <= 4 { 1 } else { 0 },
            skill_window_help: 1,
            alternate_config: 0,
            alternate_config_enabled: 0,
            texture: String::new(),
            loot_filters: if info_version >= 5 { vec![1, 1, 0] } else { vec![] },
        },
        bio: CharBio {
            version: 8,
            level: 50,
            experience: 1_000_000,
            modifier_points: 5,
            skill_points: 10,
            devotion_points: 3,
            total_devotion: 20,
            physique: 210.0,
            cunning: 130.0,
            spirit: 90.0,
            health: 4000.0,
            energy: 900.0,
        },
        inventory: CharInventory {
            version: inv_version,
            flag: 1,
            focused: 0,
            selected: 0,
            sacks: vec![InventorySack {
                temp_bool: 0,
                items: vec![InventoryItem {
                    base: item.clone(),
                    x: 1,
                    y: 2,
                }],
            }],
            equipment: Some(EquippedContainer {
                use_alternate: 0,
                equipment: vec![EquippedItem { base: item.clone(), attached: 1 }; 12],
                alternate1: 0,
                weapon1: vec![EquippedItem { base: item.clone(), attached: 0 }; 2],
                alternate2: 0,
                weapon2: vec![EquippedItem { base: item, attached: 0 }; 2],
            }),
        },
        stash: CharStash {
            version: stash_version,
            pages: vec![StashPage {
                width: 10,
                height: 18,
                items: vec![StashItem {
                    base: stash_item,
                    x: 2.0,
                    y: 3.0,
                }],
                border_index: if stash_version >= 10 { 2 } else { 0 },
                border_color_index: if stash_version >= 10 { 3 } else { 0 },
                symbol_index: if stash_version >= 10 { 4 } else { 0 },
                symbol_color_index: if stash_version >= 10 { 5 } else { 0 },
                button_name: if stash_version >= 10 {
                    "Gear".into()
                } else {
                    String::new()
                },
            }],
        },
        respawns: RespawnList {
            version: 1,
            uid_lists: [vec![], vec![], vec![]],
            spawns: [uid.clone(), uid.clone(), uid],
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
            version: skills_version,
            skills: vec![CharSkill {
                name: "records/skills/playerclass01/_classtraining_class01.dbr".into(),
                level: 32,
                enabled: 1,
                locked: 0,
                devotion_level: 0,
                experience: 0,
                sub_level: if skills_version >= 7 { 2 } else { 0 },
                active_int: if skills_version <= 6 { 1 } else { 0 },
                active_byte: if skills_version >= 7 { 1 } else { 0 },
                transition: 0,
                auto_cast_skill: String::new(),
                auto_cast_controller: String::new(),
            }],
            masteries_allowed: 2,
            skill_reclamation_points_used: 0,
            devotion_reclamation_points_used: 0,
            item_skills: vec![],
            sub_skills: if skills_version >= 6 {
                vec![SubSkill {
                    name: "sub1".into(),
                    auto_cast_skill: String::new(),
                    auto_cast_controller: String::new(),
                    parent_skill: "parent1".into(),
                }]
            } else {
                vec![]
            },
        },
        notes: NoteList {
            version: 1,
            notes: vec![],
        },
        factions: FactionList {
            version: 5,
            faction: 0,
            factions: vec![],
        },
        ui: UiSettings {
            version: ui_version,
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
            slots_per_set,
            skill_sets: vec![UiSkillSet {
                skill_set_id: if ui_version >= 7 { 1 } else { 0 },
                slots: vec![UiSlot::Other { slot_type: u32::MAX }; slots_per_set as usize],
            }],
            camera_distance: 40.0,
        },
        tutorials: TutorialList {
            version: 1,
            pages: vec![],
        },
        stats: CharStats {
            version: stats_version,
            play_time: 5000,
            deaths: 1,
            kills: 2000,
            experience_from_kills: 500_000,
            health_potions_used: 12,
            mana_potions_used: 3,
            max_level: 50,
            hits_received: 200,
            hits_inflicted: 5000,
            critical_hits_inflicted: 300,
            critical_hits_received: 5,
            greatest_damage_inflicted: 12000.0,
            stats_difficulty: [empty_diff(), empty_diff(), empty_diff()],
            champion_kills: 50,
            last_hit: 500.0,
            last_hit_by: 40.0,
            greatest_damage_received: 900.0,
            hero_kills: 20,
            items_crafted: 5,
            relics_crafted: 1,
            transcendent_relics_crafted: 0,
            mythical_relics_crafted: 0,
            shrines_restored: 20,
            one_shot_chests_opened: 4,
            lore_notes_collected: 15,
            survival_greatest_wave: if stats_version >= 9 { 100 } else { 0 },
            survival_greatest_score: if stats_version >= 9 { 123456 } else { 0 },
            survival_defenses_built: if stats_version >= 9 { 4 } else { 0 },
            survival_power_ups_activated: if stats_version >= 9 { 2 } else { 0 },
            skill_map: if stats_version >= 11 {
                vec![SkillMapEntry {
                    skill: "s1".into(),
                    active: 1,
                }]
            } else {
                vec![]
            },
            endless_souls: if stats_version >= 11 { 50 } else { 0 },
            endless_essence: if stats_version >= 11 { 10 } else { 0 },
            difficulty_skip: if stats_version >= 11 { 1 } else { 0 },
            unknown1: 0,
            unknown2: 0,
            ascendant_boss_monsters_killed: if stats_version >= 12 { 3 } else { 0 },
            hidden_chests_opened: if stats_version >= 12 { 7 } else { 0 },
        },
        crucible: if file_version >= 7 {
            Some(CrucibleTokens {
                version: 2,
                tokens_per_difficulty: [vec!["tok1".into()], vec![], vec![]],
            })
        } else {
            None
        },
    }
}

#[test]
fn roundtrip_all_expansion_save_versions_vanilla_aom_fg_foa() {
    let cases = [
        ("Vanilla", build_save_for_expansion(6, 1, EXPANSION_VANILLA, 3, 4, 5, 5, 4, 7)),
        ("Ashes of Malmouth", build_save_for_expansion(7, 2, EXPANSION_ASHES_OF_MALMOUTH, 4, 4, 6, 6, 5, 9)),
        ("Forgotten Gods", build_save_for_expansion(8, 2, EXPANSION_FORGOTTEN_GODS, 5, 4, 10, 6, 7, 11)),
        ("Fangs of Asterkarn", build_save_for_expansion(8, 2, EXPANSION_FANGS_OF_ASTERKARN, 5, 11, 11, 8, 7, 12)),
    ];

    for (label, save) in cases {
        let encoded = save.to_bytes();
        let reparsed = CharacterSave::from_bytes(&encoded)
            .unwrap_or_else(|e| panic!("{label} XOR roundtrip failed: {e}"));
        assert_eq!(reparsed, save, "{label} struct mismatch after XOR roundtrip");

        let unenc = save.to_bytes_with_seed(0);
        let mut reparsed_unenc = CharacterSave::from_bytes(&unenc)
            .unwrap_or_else(|e| panic!("{label} key=0 roundtrip failed: {e}"));
        reparsed_unenc.key_seed = save.key_seed;
        assert_eq!(reparsed_unenc, save, "{label} struct mismatch after key=0 roundtrip");
    }
}
