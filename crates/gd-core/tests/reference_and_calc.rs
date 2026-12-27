use std::path::Path;

use gd_core::calc::{BuildInput, calculate_build};
use gd_core::discovery::{detect_game_install_dirs, discover_save_roots};
use gd_core::gamedata::GameDatabase;
use gd_core::reference::ReferenceDatabase;
use gd_core::save::CharacterSave;
use gd_core::worldmap::{build_shrine_checklist, load_world_map};

#[test]
fn test_reference_databases_worldmap_and_build_calc_on_local_install() {
    let installs = detect_game_install_dirs();
    if installs.is_empty() {
        eprintln!("Skipping local reference DB test: no Grim Dawn install found");
        return;
    }
    let game_dir = &installs[0];
    let temp = tempfile::tempdir().expect("tempdir");

    let game_db = GameDatabase::load_from_game_dir(game_dir).expect("load game db");
    let ref_db = ReferenceDatabase::load_or_build(game_dir, Some(temp.path())).expect("build ref db");

    println!(
        "ReferenceDB built: items={}, monsters={}, sr_monsters={}, sr_scaling={}, pets={}, shrines={}",
        ref_db.items.len(),
        ref_db.monsters.len(),
        ref_db.sr_monsters.len(),
        ref_db.sr_scaling.len(),
        ref_db.pets.len(),
        ref_db.shrines.len(),
    );
    assert!(ref_db.items.len() > 2000, "expected thousands of items");
    assert!(ref_db.monsters.len() > 500, "expected campaign monsters");
    assert!(ref_db.sr_monsters.len() > 100, "expected separate SR monsters");
    assert!(!ref_db.pets.is_empty(), "expected player pets");
    assert!(ref_db.shrines.len() >= 50, "expected devotion shrines");

    // Verify cache hit works identically
    let cached = ReferenceDatabase::load_or_build(game_dir, Some(temp.path())).expect("load cached ref db");
    assert_eq!(cached.items.len(), ref_db.items.len());
    assert_eq!(cached.sr_monsters.len(), ref_db.sr_monsters.len());

    // Verify World Map tiles & pins from UI.arc + ARZ
    let wmap = load_world_map(game_dir, Some(temp.path())).expect("load world map");
    println!(
        "WorldMap loaded: tiles={}, pins={} ({}x{})",
        wmap.tiles.len(),
        wmap.pins.len(),
        wmap.canvas_width,
        wmap.canvas_height
    );
    assert!(!wmap.tiles.is_empty(), "expected world map tiles from UI.arc");
    assert!(!wmap.pins.is_empty(), "expected riftgate/shrine pins from ARZ");

    // Verify Build Calculator + Shrine Checklist on copied save
    let save_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".local-save-feasibility-40f42c34")
        .join("player.gdc");
    if save_path.exists() {
        let save = CharacterSave::from_file(&save_path).expect("read copied save");
        let build_input = BuildInput::from_character(&save, &game_db);
        let sheet = calculate_build(&build_input, &game_db, &ref_db);
        println!(
            "Calculated sheet for '{}': class={}, HP={}, OA={}, DA={}, armor={}, skills={}, equipped={}",
            save.header.name,
            sheet.class_name,
            sheet.health,
            sheet.offensive_ability,
            sheet.defensive_ability,
            sheet.total_armor,
            sheet.effective_skills.len(),
            build_input.equipped_items.len()
        );
        assert_eq!(sheet.class_name, "Purifier");
        assert!(sheet.health > 500);

        let checklist = build_shrine_checklist(&ref_db.shrines, Some(&save));
        let normal_restored = checklist.iter().filter(|r| r.normal_restored).count();
        println!("Shrine checklist synced: {} shrines total, {} restored in Normal", checklist.len(), normal_restored);
    }

    // Read-only audit of all local Steam/Documents character saves to inspect block versions across characters
    for root in discover_save_roots() {
        if let Ok(entries) = std::fs::read_dir(&root.path) {
            for e in entries.flatten() {
                let gdc = e.path().join("player.gdc");
                if gdc.is_file() {
                    match CharacterSave::from_file(&gdc) {
                        Ok(ch) => {
                            let bytes = std::fs::read(&gdc).unwrap();
                            assert_eq!(ch.to_bytes(), bytes, "bit-exact roundtrip failed for {:?}", gdc);
                            println!(
                                "Audited '{}' (lvl {}, exp_status={}, file_ver={}, inv={}, stash={}, skills={}, ui={}, stats={}) -> BIT-EXACT OK",
                                ch.header.name,
                                ch.header.level,
                                ch.header.expansion_status,
                                ch.version,
                                ch.inventory.version,
                                ch.stash.version,
                                ch.skills.version,
                                ch.ui.version,
                                ch.stats.version,
                            );
                        }
                        Err(err) => {
                            panic!("Failed parsing local save {:?}: {}", gdc, err);
                        }
                    }
                }
            }
        }
    }
}
