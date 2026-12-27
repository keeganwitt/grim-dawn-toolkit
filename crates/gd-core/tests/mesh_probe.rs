use std::path::Path;

use gd_core::discovery::detect_game_install_dirs;
use gd_core::mesh::build_character_render_scene;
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
    println!(
        "3D Scene for '{}': {} parts, warnings={:?}",
        scene.character_name,
        scene.parts.len(),
        scene.warnings
    );
    for p in &scene.parts {
        let mut nx_sum = 0.0f32;
        let mut ny_sum = 0.0f32;
        let mut nz_sum = 0.0f32;
        let mut nlen_sum = 0.0f32;
        let ncnt = (p.normals.len() / 3).max(1);
        for c in p.normals.chunks_exact(3) {
            nx_sum += c[0];
            ny_sum += c[1];
            nz_sum += c[2];
            nlen_sum += (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        }
        let u_min = p.uvs.iter().step_by(2).copied().fold(f32::INFINITY, f32::min);
        let u_max = p.uvs.iter().step_by(2).copied().fold(f32::NEG_INFINITY, f32::max);
        let v_min = p.uvs.iter().skip(1).step_by(2).copied().fold(f32::INFINITY, f32::min);
        let v_max = p.uvs.iter().skip(1).step_by(2).copied().fold(f32::NEG_INFINITY, f32::max);
        println!(
            "  [{}] {} -> {} verts, {} tris, tex={}, glow={}, avg_nlen={:.3} avg_n=({:.2},{:.2},{:.2}) uv=({:.2}..{:.2},{:.2}..{:.2})",
            p.slot,
            p.label,
            p.positions.len() / 3,
            p.indices.len() / 3,
            p.base_texture_url.is_some(),
            p.glow_texture_url.is_some(),
            nlen_sum / ncnt as f32,
            nx_sum / ncnt as f32,
            ny_sum / ncnt as f32,
            nz_sum / ncnt as f32,
            u_min,
            u_max,
            v_min,
            v_max,
        );
    }
    assert!(scene.parts.len() >= 6, "expected head + armor + weapon parts");
    assert!(
        scene.parts.iter().all(|p| !p.positions.is_empty() && !p.indices.is_empty()),
        "all parts must have geometry"
    );
}
