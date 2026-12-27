use std::path::Path;

use gd_core::CharacterSave;

#[test]
fn roundtrip_local_copied_steam_save_bit_for_bit() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let save_path = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".local-save-feasibility-40f42c34")
        .join("player.gdc");

    if !save_path.exists() {
        eprintln!("Skipping local save test: {:?} not present", save_path);
        return;
    }

    let original_bytes = std::fs::read(&save_path).expect("read copied player.gdc");
    let save = CharacterSave::from_bytes(&original_bytes).expect("parse player.gdc completely");

    println!(
        "Parsed '{}' (lvl {}, class {}, file_ver={}, key=0x{:08x})",
        save.header.name, save.header.level, save.header.class_id, save.version, save.key_seed
    );
    println!(
        "Bio: stat_pts={}, skill_pts={}, dev_pts={}/{}, phy={}, cun={}, spi={}",
        save.bio.modifier_points,
        save.bio.skill_points,
        save.bio.devotion_points,
        save.bio.total_devotion,
        save.bio.physique,
        save.bio.cunning,
        save.bio.spirit
    );
    println!(
        "Block versions: hdr={}, info={}, bio={}, inv={}, stash={}, skills={}, ui={}, stats={}",
        save.header.version,
        save.info.version,
        save.bio.version,
        save.inventory.version,
        save.stash.version,
        save.skills.version,
        save.ui.version,
        save.stats.version
    );
    println!("Skills ({} entries):", save.skills.skills.len());
    for sk in &save.skills.skills {
        if sk.level > 0 || sk.devotion_level > 0 {
            println!(
                "  {} (lvl={}, dev_lvl={}, enabled={}, auto={:?})",
                sk.name, sk.level, sk.devotion_level, sk.enabled, sk.auto_cast_skill
            );
        }
    }

    let reencoded = save.to_bytes();
    assert_eq!(
        reencoded.len(),
        original_bytes.len(),
        "reencoded length must match original"
    );
    assert_eq!(
        reencoded, original_bytes,
        "reencoded bytes must match original bit-for-bit"
    );

    let unencrypted_bytes = save.to_bytes_with_seed(0);
    assert_eq!(&unencrypted_bytes[0..4], &0x5555_5555u32.to_le_bytes());
    let mut reparsed_unencrypted =
        CharacterSave::from_bytes(&unencrypted_bytes).expect("reparse key=0 save");
    reparsed_unencrypted.key_seed = save.key_seed;
    assert_eq!(reparsed_unencrypted, save);
}
