use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::archive::{
    DbrRecord, EXPANSION_LAYERS, ITEM_ARC_LAYERS, decode_tex_to_rgba, encode_rgba_png_data_url,
    load_arc_entries_where, load_arz_records_where, normalize_tex_key, read_u16_le, read_u32_le,
};
use crate::error::{GdError, Result};
use crate::gamedata::normalize_record_path;
use crate::save::CharacterSave;

pub const CREATURE_ARC_LAYERS: [&str; 4] = [
    "resources/Creatures.arc",
    "gdx1/resources/Creatures.arc",
    "gdx2/resources/Creatures.arc",
    "gdx3/resources/Creatures.arc",
];

#[derive(Debug, Clone)]
pub struct MshSubmesh {
    pub material_index: u32,
    pub first_triangle: u32,
    pub num_triangles: u32,
}

#[derive(Debug, Clone, Default)]
pub struct MshMaterial {
    pub shader: String,
    pub base_texture: Option<String>,
    pub bump_texture: Option<String>,
    pub glow_texture: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MshBone {
    pub name: String,
    pub first_child: u32,
    pub num_children: u32,
    pub local_matrix: [f32; 16],
}

#[derive(Debug, Clone)]
pub struct ParsedMsh {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u16>,
    pub submeshes: Vec<MshSubmesh>,
    pub materials: Vec<MshMaterial>,
    pub bones: Vec<MshBone>,
    pub bone_world_matrices: HashMap<String, [f32; 16]>,
    pub attach_points: HashMap<String, [f32; 16]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderMeshPart {
    pub label: String,
    pub slot: String,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u16>,
    pub transform: [f32; 16],
    pub base_texture_url: Option<String>,
    pub glow_texture_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterRenderScene {
    pub character_name: String,
    pub parts: Vec<RenderMeshPart>,
    pub warnings: Vec<String>,
}

pub fn identity_mat4() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
}

// Column-major 4x4 matrix from basis axes (x, y, z) and translation origin.
fn mat4_from_axes_origin(x: [f32; 3], y: [f32; 3], z: [f32; 3], o: [f32; 3]) -> [f32; 16] {
    [
        x[0], x[1], x[2], 0.0,
        y[0], y[1], y[2], 0.0,
        z[0], z[1], z[2], 0.0,
        o[0], o[1], o[2], 1.0,
    ]
}

fn mul_mat4(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = a[0 * 4 + row] * b[col * 4 + 0]
                + a[1 * 4 + row] * b[col * 4 + 1]
                + a[2 * 4 + row] * b[col * 4 + 2]
                + a[3 * 4 + row] * b[col * 4 + 3];
        }
    }
    out
}

fn read_f32_le(data: &[u8], off: usize) -> Result<f32> {
    Ok(f32::from_bits(read_u32_le(data, off)?))
}

pub fn parse_msh(data: &[u8]) -> Result<ParsedMsh> {
    if data.len() < 4 || &data[0..3] != b"MSH" {
        return Err(GdError::ValidationFailed("Invalid MSH header".to_string()));
    }

    let mut chunks: HashMap<u32, &[u8]> = HashMap::new();
    let mut off = 4usize;
    while off + 8 <= data.len() {
        let cid = read_u32_le(data, off)?;
        let clen = read_u32_le(data, off + 4)? as usize;
        if off + 8 + clen > data.len() {
            break;
        }
        chunks.insert(cid, &data[off + 8..off + 8 + clen]);
        off += 8 + clen;
    }

    let (positions, normals, uvs) = if let Some(c4) = chunks.get(&4) {
        parse_vertex_chunk(c4)?
    } else {
        return Err(GdError::ValidationFailed("MSH missing vertex buffer chunk".to_string()));
    };

    let (indices, submeshes) = if let Some(c5) = chunks.get(&5) {
        parse_index_chunk(c5)?
    } else {
        return Err(GdError::ValidationFailed("MSH missing index buffer chunk".to_string()));
    };

    let bones = if let Some(c6) = chunks.get(&6) {
        parse_bone_chunk(c6)?
    } else {
        Vec::new()
    };

    let bone_world_matrices = compute_bone_world_matrices(&bones);

    let materials = if let Some(c7) = chunks.get(&7) {
        parse_material_chunk(c7)
    } else {
        Vec::new()
    };

    let attach_points = if let Some(c3) = chunks.get(&3) {
        parse_attach_points(c3, &bone_world_matrices)
    } else {
        HashMap::new()
    };

    Ok(ParsedMsh {
        positions,
        normals,
        uvs,
        indices,
        submeshes,
        materials,
        bones,
        bone_world_matrices,
        attach_points,
    })
}

fn parse_vertex_chunk(c4: &[u8]) -> Result<(Vec<f32>, Vec<f32>, Vec<f32>)> {
    let num_attrs = read_u32_le(c4, 0)? as usize;
    let stride = read_u32_le(c4, 4)? as usize;
    let vertex_count = read_u32_le(c4, 8)? as usize;

    let mut pos_off = None;
    let mut norm_off = None;
    let mut uv_off = None;
    let mut attr_cursor = 0usize;

    for i in 0..num_attrs {
        let attr_id = read_u32_le(c4, 12 + i * 4)?;
        let size = match attr_id {
            0 => {
                pos_off = Some(attr_cursor);
                12
            }
            1 => {
                norm_off = Some(attr_cursor);
                12
            }
            2 | 3 => 12,
            4 => {
                uv_off = Some(attr_cursor);
                8
            }
            5 => 16,
            6 => 4,
            7 => 4,
            _ => 4,
        };
        attr_cursor += size;
    }

    let data_start = 12 + num_attrs * 4;
    let mut positions = Vec::with_capacity(vertex_count * 3);
    let mut normals = Vec::with_capacity(vertex_count * 3);
    let mut uvs = Vec::with_capacity(vertex_count * 2);

    for v in 0..vertex_count {
        let base = data_start + v * stride;
        if base + stride > c4.len() {
            break;
        }
        if let Some(po) = pos_off {
            positions.push(read_f32_le(c4, base + po)?);
            positions.push(read_f32_le(c4, base + po + 4)?);
            positions.push(read_f32_le(c4, base + po + 8)?);
        } else {
            positions.extend_from_slice(&[0.0, 0.0, 0.0]);
        }
        if let Some(no) = norm_off {
            normals.push(read_f32_le(c4, base + no)?);
            normals.push(read_f32_le(c4, base + no + 4)?);
            normals.push(read_f32_le(c4, base + no + 8)?);
        } else {
            normals.extend_from_slice(&[0.0, 1.0, 0.0]);
        }
        if let Some(uo) = uv_off {
            uvs.push(read_f32_le(c4, base + uo)?);
            uvs.push(read_f32_le(c4, base + uo + 4)?);
        } else {
            uvs.extend_from_slice(&[0.0, 0.0]);
        }
    }

    Ok((positions, normals, uvs))
}

fn parse_index_chunk(c5: &[u8]) -> Result<(Vec<u16>, Vec<MshSubmesh>)> {
    let num_triangles = read_u32_le(c5, 0)? as usize;
    let num_submeshes = read_u32_le(c5, 4)? as usize;
    let idx_count = num_triangles * 3;
    let mut indices = Vec::with_capacity(idx_count);
    let mut pos = 8usize;
    for _ in 0..idx_count {
        indices.push(read_u16_le(c5, pos)?);
        pos += 2;
    }

    let mut submeshes = Vec::with_capacity(num_submeshes);
    for _ in 0..num_submeshes {
        if pos + 44 > c5.len() {
            break;
        }
        let material_index = read_u32_le(c5, pos)?;
        let first_triangle = read_u32_le(c5, pos + 4)?;
        let tri_count = read_u32_le(c5, pos + 8)?;
        let num_bone_refs = read_u32_le(c5, pos + 40)? as usize;
        pos += 44 + num_bone_refs * 4;
        submeshes.push(MshSubmesh {
            material_index,
            first_triangle,
            num_triangles: tri_count,
        });
    }

    if submeshes.is_empty() && num_triangles > 0 {
        submeshes.push(MshSubmesh {
            material_index: 0,
            first_triangle: 0,
            num_triangles: num_triangles as u32,
        });
    }

    Ok((indices, submeshes))
}

fn parse_bone_chunk(c6: &[u8]) -> Result<Vec<MshBone>> {
    if c6.len() < 4 {
        return Ok(Vec::new());
    }
    let count = read_u32_le(c6, 0)? as usize;
    let mut bones = Vec::with_capacity(count);
    let mut pos = 4usize;
    for _ in 0..count {
        if pos + 88 > c6.len() {
            break;
        }
        let name_bytes = &c6[pos..pos + 32];
        let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(32);
        let name = String::from_utf8_lossy(&name_bytes[..end]).into_owned();
        let first_child = read_u32_le(c6, pos + 32)?;
        let num_children = read_u32_le(c6, pos + 36)?;
        let mut f = [0.0f32; 12];
        for (i, slot) in f.iter_mut().enumerate() {
            *slot = read_f32_le(c6, pos + 40 + i * 4)?;
        }
        let local_matrix = mat4_from_axes_origin(
            [f[0], f[1], f[2]],
            [f[3], f[4], f[5]],
            [f[6], f[7], f[8]],
            [f[9], f[10], f[11]],
        );
        bones.push(MshBone {
            name,
            first_child,
            num_children,
            local_matrix,
        });
        pos += 88;
    }
    Ok(bones)
}

fn compute_bone_world_matrices(bones: &[MshBone]) -> HashMap<String, [f32; 16]> {
    let mut out = HashMap::new();
    if bones.is_empty() {
        return out;
    }
    let mut stack = vec![(0usize, identity_mat4())];
    let mut visited = vec![false; bones.len()];
    while let Some((idx, parent_world)) = stack.pop() {
        if idx >= bones.len() || visited[idx] {
            continue;
        }
        visited[idx] = true;
        let bone = &bones[idx];
        let world = mul_mat4(&parent_world, &bone.local_matrix);
        out.insert(bone.name.clone(), world);
        let start = bone.first_child as usize;
        let end = start.saturating_add(bone.num_children as usize).min(bones.len());
        for child_idx in start..end {
            stack.push((child_idx, world));
        }
    }
    out
}

fn parse_material_chunk(c7: &[u8]) -> Vec<MshMaterial> {
    let mut mats = Vec::new();
    let Ok(nmat) = read_u32_le(c7, 0) else {
        return mats;
    };
    let mut pos = 4usize;
    for _ in 0..nmat {
        let Ok(slen) = read_u32_le(c7, pos) else {
            break;
        };
        pos += 4;
        if pos + slen as usize > c7.len() {
            break;
        }
        let shader = String::from_utf8_lossy(&c7[pos..pos + slen as usize]).into_owned();
        pos += slen as usize;
        let Ok(nparam) = read_u32_le(c7, pos) else {
            break;
        };
        pos += 4;
        let mut mat = MshMaterial {
            shader,
            ..Default::default()
        };
        for _ in 0..nparam {
            let Ok(plen) = read_u32_le(c7, pos) else {
                break;
            };
            pos += 4;
            if pos + plen as usize + 4 > c7.len() {
                break;
            }
            let pname = String::from_utf8_lossy(&c7[pos..pos + plen as usize]).into_owned();
            pos += plen as usize;
            let Ok(ptype) = read_u32_le(c7, pos) else {
                break;
            };
            pos += 4;
            match ptype {
                7 | 12 => {
                    let Ok(vlen) = read_u32_le(c7, pos) else {
                        break;
                    };
                    pos += 4;
                    if pos + vlen as usize > c7.len() {
                        break;
                    }
                    let val = String::from_utf8_lossy(&c7[pos..pos + vlen as usize]).into_owned();
                    pos += vlen as usize;
                    if !val.is_empty() {
                        match pname.as_str() {
                            "baseTexture" => mat.base_texture = Some(normalize_record_path(&val)),
                            "bumpTexture" => mat.bump_texture = Some(normalize_record_path(&val)),
                            "glowTexture" => mat.glow_texture = Some(normalize_record_path(&val)),
                            _ => {}
                        }
                    }
                }
                9 => pos += 12,
                8 => pos += 16,
                11 => pos += 8,
                1 | 2 | 10 => pos += 4,
                _ => break,
            }
        }
        mats.push(mat);
    }
    mats
}

fn parse_attach_points(
    c3: &[u8],
    bone_world_matrices: &HashMap<String, [f32; 16]>,
) -> HashMap<String, [f32; 16]> {
    let text = String::from_utf8_lossy(c3);
    let mut out = HashMap::new();
    for block in text.split("AttachPoint").skip(1) {
        let Some(body_start) = block.find('{') else {
            continue;
        };
        let Some(body_end) = block[body_start..].find('}') else {
            continue;
        };
        let body = &block[body_start + 1..body_start + body_end];
        let mut name = String::new();
        let mut parent = String::new();
        let mut origin = [0.0f32; 3];
        let mut x_axis = [1.0f32, 0.0, 0.0];
        let mut y_axis = [0.0f32, 1.0, 0.0];
        let mut z_axis = [0.0f32, 0.0, 1.0];

        for line in body.lines() {
            let trimmed = line.trim();
            let Some((k, v)) = trimmed.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "name" => name = val.trim_matches('"').to_string(),
                "parent" => parent = val.trim_matches('"').to_string(),
                "origin" => origin = parse_vec3_tuple(val).unwrap_or(origin),
                "xAxis" => x_axis = parse_vec3_tuple(val).unwrap_or(x_axis),
                "yAxis" => y_axis = parse_vec3_tuple(val).unwrap_or(y_axis),
                "zAxis" => z_axis = parse_vec3_tuple(val).unwrap_or(z_axis),
                _ => {}
            }
        }
        if name.is_empty() {
            continue;
        }
        let local = mat4_from_axes_origin(x_axis, y_axis, z_axis, origin);
        let world = bone_world_matrices
            .get(&parent)
            .map(|pw| mul_mat4(pw, &local))
            .unwrap_or(local);
        out.insert(name, world);
    }
    out
}

fn parse_vec3_tuple(s: &str) -> Option<[f32; 3]> {
    let inner = s.trim().trim_start_matches('(').trim_end_matches(')');
    let parts: Vec<f32> = inner
        .split(',')
        .filter_map(|p| p.trim().parse::<f32>().ok())
        .collect();
    if parts.len() == 3 {
        Some([parts[0], parts[1], parts[2]])
    } else {
        None
    }
}

pub fn build_character_render_scene(
    save: &CharacterSave,
    game_dir: &Path,
) -> Result<CharacterRenderScene> {
    build_character_render_scene_with_weapon_set(save, game_dir, None)
}

pub fn build_character_render_scene_with_weapon_set(
    save: &CharacterSave,
    game_dir: &Path,
    weapon_set_override: Option<u8>,
) -> Result<CharacterRenderScene> {
    build_character_render_scene_with_options(save, game_dir, weapon_set_override, None)
}

pub fn build_speculative_render_scene(
    is_male: bool,
    equipped_items: &BTreeMap<String, String>,
    game_dir: &Path,
) -> Result<CharacterRenderScene> {
    let worn_slots = [
        "Head",
        "Chest",
        "Legs",
        "Feet",
        "Hands",
        "Shoulders",
        "Main Hand",
        "Off Hand",
    ];
    let mut active_slots = Vec::new();
    for slot_name in worn_slots {
        if let Some(id) = equipped_items.get(slot_name).filter(|s| !s.is_empty()) {
            active_slots.push((slot_name, normalize_record_path(id)));
        }
    }
    build_render_scene_from_slots("Speculative Build", is_male, None, active_slots, game_dir)
}

pub fn build_character_render_scene_with_options(
    save: &CharacterSave,
    game_dir: &Path,
    weapon_set_override: Option<u8>,
    transmute_overrides: Option<&HashMap<String, Option<String>>>,
) -> Result<CharacterRenderScene> {
    let is_male = save.header.sex != 0;
    let mut active_slots: Vec<(&str, String)> = Vec::new();
    if let Some(eq) = &save.inventory.equipment {
        // Only armor slots that have worn body meshes (jewelry/waist/medal/relic meshes are ground-drop loot props).
        let worn_armor_slots: [(usize, &str); 6] = [
            (0, "Head"),
            (2, "Chest"),
            (3, "Legs"),
            (4, "Feet"),
            (5, "Hands"),
            (9, "Shoulders"),
        ];
        for (idx, slot_name) in worn_armor_slots {
            if let Some(item) = eq.equipment.get(idx) {
                let visual_id: &str = if let Some(overrides) = transmute_overrides
                    && let Some(ov) = overrides.get(slot_name)
                {
                    match ov.as_deref().filter(|s| !s.is_empty()) {
                        Some(id) => id,
                        None => &item.base.item_id,
                    }
                } else if !item.base.transmute_id.is_empty() {
                    &item.base.transmute_id
                } else {
                    &item.base.item_id
                };
                if !visual_id.is_empty() {
                    active_slots.push((slot_name, normalize_record_path(visual_id)));
                }
            }
        }
        let use_alt = match weapon_set_override {
            Some(1) => false,
            Some(2) => true,
            _ => eq.use_alternate != 0,
        };
        let weapons = if use_alt { &eq.weapon2 } else { &eq.weapon1 };
        let set_num = if use_alt { 2 } else { 1 };
        for (idx, slot_name, override_key) in [
            (0, "Main Hand", format!("Weapon {set_num} Main")),
            (1, "Off Hand", format!("Weapon {set_num} Off")),
        ] {
            if let Some(item) = weapons.get(idx) {
                let visual_id: &str = if let Some(overrides) = transmute_overrides
                    && let Some(ov) = overrides
                        .get(&override_key)
                        .or_else(|| overrides.get(slot_name))
                {
                    match ov.as_deref().filter(|s| !s.is_empty()) {
                        Some(id) => id,
                        None => &item.base.item_id,
                    }
                } else if !item.base.transmute_id.is_empty() {
                    &item.base.transmute_id
                } else {
                    &item.base.item_id
                };
                if !visual_id.is_empty() {
                    active_slots.push((slot_name, normalize_record_path(visual_id)));
                }
            }
        }
    }

    let pc_tex = (!save.info.texture.is_empty()).then_some(save.info.texture.as_str());
    build_render_scene_from_slots(&save.header.name, is_male, pc_tex, active_slots, game_dir)
}

fn build_render_scene_from_slots(
    character_name: &str,
    is_male: bool,
    pc_texture_override: Option<&str>,
    active_slots: Vec<(&str, String)>,
    game_dir: &Path,
) -> Result<CharacterRenderScene> {
    let pc_dbr = if is_male {
        "records/creatures/pc/malepc01.dbr"
    } else {
        "records/creatures/pc/femalepc01.dbr"
    };

    let mut wanted_dbrs: HashSet<String> = HashSet::new();
    wanted_dbrs.insert(pc_dbr.to_string());
    for (_, norm) in &active_slots {
        wanted_dbrs.insert(norm.clone());
    }

    let mut records: HashMap<String, DbrRecord> = HashMap::new();
    for (_, arz_rel, _, _) in EXPANSION_LAYERS {
        let p = game_dir.join(arz_rel);
        if p.is_file() {
            load_arz_records_where(&p, |n| wanted_dbrs.contains(n), &mut records)?;
        }
    }

    let equipped_slot_set: HashSet<&str> = active_slots.iter().map(|(s, _)| *s).collect();
    let mut default_gear_dbrs: Vec<(&str, String)> = Vec::new();
    if let Some(pc_rec) = records.get(pc_dbr) {
        let defaults = [
            ("Chest", "defaultChestPiece"),
            ("Legs", "defaultLegsPiece"),
            ("Hands", "defaultHandsPiece"),
            ("Feet", "defaultFeetPiece"),
            ("Head", "defaultHeadPiece"),
        ];
        for (slot_name, field) in defaults {
            if !equipped_slot_set.contains(slot_name)
                && let Some(dbr) = pc_rec.first(field).filter(|s| !s.is_empty())
            {
                default_gear_dbrs.push((slot_name, normalize_record_path(dbr)));
            }
        }
    }
    if !default_gear_dbrs.is_empty() {
        let wanted_defaults: HashSet<String> =
            default_gear_dbrs.iter().map(|(_, d)| d.clone()).collect();
        for (_, arz_rel, _, _) in EXPANSION_LAYERS {
            let p = game_dir.join(arz_rel);
            if p.is_file() {
                load_arz_records_where(&p, |n| wanted_defaults.contains(n), &mut records)?;
            }
        }
    }

    let mut requested_meshes: Vec<(String, String, String, Option<String>, Option<String>, Option<String>)> =
        Vec::new();

    let hero_head_mesh = records
        .get(pc_dbr)
        .and_then(|r| r.first("mesh"))
        .filter(|s| !s.is_empty())
        .map(normalize_record_path)
        .unwrap_or_else(|| {
            if is_male {
                "creatures/pc/hero_00.msh".to_string()
            } else {
                "creatures/pc/heroine_00_head.msh".to_string()
            }
        });
    let pc_base_tex = if let Some(tex) = pc_texture_override {
        Some(normalize_record_path(tex))
    } else {
        records
            .get(pc_dbr)
            .and_then(|r| r.first("playerTextures").or_else(|| r.first("baseTexture")))
            .filter(|s| !s.is_empty())
            .map(normalize_record_path)
    };
    requested_meshes.push((
        "Hero Head".to_string(),
        "Body".to_string(),
        hero_head_mesh,
        pc_base_tex.clone(),
        None,
        None,
    ));

    for (slot_name, dbr_id) in active_slots.iter().chain(default_gear_dbrs.iter()) {
        let Some(rec) = records.get(dbr_id) else {
            continue;
        };
        let mesh_raw = pick_mesh_field(rec, is_male);
        let Some(mesh_path) = mesh_raw else {
            continue;
        };
        let base_tex = pick_texture_field(rec, is_male, "baseTexture");
        let glow_tex = pick_texture_field(rec, is_male, "glowTexture");
        let attach = match *slot_name {
            "Main Hand" => Some("R Hand".to_string()),
            "Off Hand" => Some("L Hand".to_string()),
            _ => None,
        };
        let label = dbr_id
            .rsplit('/')
            .next()
            .unwrap_or(dbr_id)
            .trim_end_matches(".dbr")
            .to_string();
        requested_meshes.push((label, (*slot_name).to_string(), mesh_path, base_tex, glow_tex, attach));
    }

    let mut wanted_creature_entries = HashSet::new();
    let mut wanted_item_entries = HashSet::new();
    for (_, _, mpath, btex, gtex, _) in &requested_meshes {
        register_arc_path(mpath, &mut wanted_creature_entries, &mut wanted_item_entries);
        if let Some(t) = btex {
            register_arc_path(t, &mut wanted_creature_entries, &mut wanted_item_entries);
        }
        if let Some(t) = gtex {
            register_arc_path(t, &mut wanted_creature_entries, &mut wanted_item_entries);
        }
    }

    let mut creature_files = HashMap::new();
    for rel in CREATURE_ARC_LAYERS {
        let p = game_dir.join(rel);
        if p.is_file() {
            let _ = load_arc_entries_where(&p, |n| wanted_creature_entries.contains(n), &mut creature_files);
        }
    }
    let mut item_files = HashMap::new();
    for rel in ITEM_ARC_LAYERS {
        let p = game_dir.join(rel);
        if p.is_file() {
            let _ = load_arc_entries_where(&p, |n| wanted_item_entries.contains(n), &mut item_files);
        }
    }

    let mut parsed_meshes: Vec<(String, String, ParsedMsh, Option<String>, Option<String>, Option<String>)> =
        Vec::new();
    let mut warnings = Vec::new();
    let mut extra_creature_tex = HashSet::new();
    let mut extra_item_tex = HashSet::new();

    for (label, slot, mpath, btex, gtex, attach) in requested_meshes {
        let Some(raw) = lookup_arc_file(&mpath, &creature_files, &item_files) else {
            warnings.push(format!("{slot}: mesh not found in archives ({mpath})"));
            continue;
        };
        match parse_msh(raw) {
            Ok(parsed) => {
                let effective_base = btex.or_else(|| {
                    parsed
                        .materials
                        .first()
                        .and_then(|m| m.base_texture.clone())
                });
                let effective_glow = gtex.or_else(|| {
                    parsed
                        .materials
                        .first()
                        .and_then(|m| m.glow_texture.clone())
                });
                if let Some(ref t) = effective_base
                    && lookup_arc_file(t, &creature_files, &item_files).is_none()
                {
                    register_arc_path(t, &mut extra_creature_tex, &mut extra_item_tex);
                }
                if let Some(ref t) = effective_glow
                    && lookup_arc_file(t, &creature_files, &item_files).is_none()
                {
                    register_arc_path(t, &mut extra_creature_tex, &mut extra_item_tex);
                }
                parsed_meshes.push((label, slot, parsed, effective_base, effective_glow, attach));
            }
            Err(err) => {
                warnings.push(format!("{slot}: failed to parse mesh {mpath}: {err}"));
            }
        }
    }

    if !extra_creature_tex.is_empty() {
        for rel in CREATURE_ARC_LAYERS {
            let p = game_dir.join(rel);
            if p.is_file() {
                let _ = load_arc_entries_where(&p, |n| extra_creature_tex.contains(n), &mut creature_files);
            }
        }
    }
    if !extra_item_tex.is_empty() {
        for rel in ITEM_ARC_LAYERS {
            let p = game_dir.join(rel);
            if p.is_file() {
                let _ = load_arc_entries_where(&p, |n| extra_item_tex.contains(n), &mut item_files);
            }
        }
    }

    let hero_attach_points: HashMap<String, [f32; 16]> = parsed_meshes
        .first()
        .map(|(_, _, m, _, _, _)| m.attach_points.clone())
        .unwrap_or_default();

    let mut tex_cache: HashMap<String, Option<String>> = HashMap::new();
    let mut resolve_tex_url = |maybe_path: Option<String>| -> Option<String> {
        let path = maybe_path?;
        if let Some(cached) = tex_cache.get(&path) {
            return cached.clone();
        }
        let url = lookup_arc_file(&path, &creature_files, &item_files)
            .and_then(|raw| decode_tex_to_rgba(raw).ok())
            .and_then(|(w, h, rgba)| encode_rgba_png_data_url(w, h, &rgba).ok());
        tex_cache.insert(path, url.clone());
        url
    };

    let mut parts = Vec::new();
    for (label, slot, parsed, base_tex, glow_tex, attach) in parsed_meshes {
        let transform = attach
            .as_deref()
            .and_then(|ap| hero_attach_points.get(ap).copied())
            .unwrap_or_else(identity_mat4);
        let base_texture_url = resolve_tex_url(base_tex);
        let glow_texture_url = resolve_tex_url(glow_tex);
        parts.push(RenderMeshPart {
            label,
            slot,
            positions: parsed.positions,
            normals: parsed.normals,
            uvs: parsed.uvs,
            indices: parsed.indices,
            transform,
            base_texture_url,
            glow_texture_url,
        });
    }

    Ok(CharacterRenderScene {
        character_name: character_name.to_string(),
        parts,
        warnings,
    })
}

fn pick_mesh_field(rec: &DbrRecord, is_male: bool) -> Option<String> {
    let candidates: &[&str] = if is_male {
        &["armorMaleMesh", "maleMesh", "mesh", "armorFemaleMesh", "femaleMesh"]
    } else {
        &["armorFemaleMesh", "femaleMesh", "mesh", "armorMaleMesh", "maleMesh"]
    };
    for &key in candidates {
        if let Some(val) = rec.first(key).filter(|s| !s.is_empty()) {
            return Some(normalize_record_path(val));
        }
    }
    None
}

fn pick_texture_field(rec: &DbrRecord, is_male: bool, kind: &str) -> Option<String> {
    let gender_key = match (is_male, kind) {
        (true, "baseTexture") => "baseTexture",
        (false, "baseTexture") => "femaleBaseTexture",
        (true, "glowTexture") => "glowTexture",
        _ => kind,
    };
    rec.first(gender_key)
        .or_else(|| rec.first(kind))
        .filter(|s| !s.is_empty())
        .map(normalize_record_path)
}

fn lookup_arc_file<'a>(
    full_path: &str,
    c_map: &'a HashMap<String, Vec<u8>>,
    i_map: &'a HashMap<String, Vec<u8>>,
) -> Option<&'a Vec<u8>> {
    let norm = normalize_record_path(full_path);
    if let Some(stripped) = norm.strip_prefix("creatures/") {
        c_map.get(stripped).or_else(|| i_map.get(stripped))
    } else if let Some(stripped) = norm.strip_prefix("items/") {
        i_map.get(stripped).or_else(|| c_map.get(stripped))
    } else {
        i_map.get(&norm).or_else(|| c_map.get(&norm))
    }
}

fn register_arc_path(
    full_path: &str,
    creatures: &mut HashSet<String>,
    items: &mut HashSet<String>,
) {
    let norm = normalize_record_path(full_path);
    if norm.starts_with("creatures/") {
        creatures.insert(normalize_tex_key(&norm, "creatures/"));
    } else if norm.starts_with("items/") {
        items.insert(normalize_tex_key(&norm, "items/"));
    } else {
        items.insert(norm.clone());
        creatures.insert(norm);
    }
}
