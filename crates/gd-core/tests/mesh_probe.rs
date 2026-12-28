use std::path::Path;

use gd_core::discovery::detect_game_install_dirs;
use gd_core::mesh::{build_character_render_scene, build_speculative_render_scene};
use gd_core::save::CharacterSave;

#[test]
fn build_3d_scene_for_copied_steam_character() {
    let installs = detect_game_install_dirs();
    if installs.is_empty() {
        return;
    }
    let save_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".local-save-feasibility-40f42c34")
        .join("player.gdc");
    if !save_path.exists() {
        return;
    }

    let save = CharacterSave::from_file(&save_path).expect("load copied save");
    let scene = build_character_render_scene(&save, &installs[0]).expect("build 3D render scene");
    assert!(scene.parts.len() >= 6, "expected head + armor + weapon parts");
    assert!(
        scene.parts.iter().all(|p| !p.positions.is_empty() && !p.indices.is_empty()),
        "all parts must have geometry"
    );

    let naked = build_speculative_render_scene(true, &std::collections::BTreeMap::new(), &installs[0])
        .expect("build naked male speculative scene");
    assert_eq!(naked.parts.len(), 5, "expected head + 4 default gear parts");
    assert!(
        naked.parts.iter().all(|p| p.base_texture_url.is_some()),
        "all default gear parts must resolve textures"
    );
}
