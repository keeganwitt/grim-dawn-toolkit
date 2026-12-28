use std::collections::{HashMap, HashSet};
use std::path::Path;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::archive::{
    DbrRecord, EXPANSION_LAYERS, compute_game_dir_fingerprint, decode_tex_to_rgba,
    load_all_text_tags, load_arc_entries_where, load_arz_records_where, normalize_tex_key,
    resolve_tag,
};
use crate::error::Result;
use crate::gamedata::normalize_record_path;
use crate::reference::ShrineEntry;
use crate::save::CharacterSave;

const WORLDMAP_CACHE_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapPin {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapLabel {
    pub name: String,
    pub primary: bool,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapTileInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldMapPayload {
    pub fingerprint: String,
    pub tiles: Vec<MapTileInfo>,
    pub pins: Vec<MapPin>,
    #[serde(default)]
    pub labels: Vec<MapLabel>,
    pub canvas_width: i32,
    pub canvas_height: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShrineStatusRow {
    pub shrine: ShrineEntry,
    pub normal_discovered: bool,
    pub normal_restored: bool,
    pub elite_discovered: bool,
    pub elite_restored: bool,
    pub ultimate_discovered: bool,
    pub ultimate_restored: bool,
}

pub fn build_shrine_checklist(
    shrines: &[ShrineEntry],
    character: Option<&CharacterSave>,
) -> Vec<ShrineStatusRow> {
    let uid_sets: [HashSet<String>; 6] = if let Some(ch) = character {
        std::array::from_fn(|i| {
            ch.shrines.uid_lists[i]
                .iter()
                .map(|u| u.0.iter().map(|b| format!("{b:02x}")).collect::<String>())
                .collect()
        })
    } else {
        Default::default()
    };

    // GDCharShrineList stores 3 interleaved (restored, discovered) pairs:
    // [0,1] = Normal (restored, discovered), [2,3] = Elite, [4,5] = Ultimate.
    shrines
        .iter()
        .map(|s| {
            let hex = s.uid_hex.as_deref().unwrap_or("");
            let has = |idx: usize| !hex.is_empty() && uid_sets[idx].contains(hex);
            ShrineStatusRow {
                shrine: s.clone(),
                normal_restored: has(0),
                normal_discovered: has(1) || has(0),
                elite_restored: has(2),
                elite_discovered: has(3) || has(2),
                ultimate_restored: has(4),
                ultimate_discovered: has(5) || has(4),
            }
        })
        .collect()
}

pub fn load_world_map(game_dir: &Path, cache_dir: Option<&Path>) -> Result<WorldMapPayload> {
    let fingerprint = compute_game_dir_fingerprint(game_dir);
    let cache_file = cache_dir.map(|d| {
        d.join(format!(
            "worldmap_v{WORLDMAP_CACHE_VERSION}_{}.json",
            &fingerprint[..16]
        ))
    });
    if let Some(ref path) = cache_file
        && path.is_file()
        && let Ok(bytes) = std::fs::read(path)
        && let Ok(cached) = serde_json::from_slice::<WorldMapPayload>(&bytes)
        && cached.fingerprint == fingerprint
    {
        return Ok(cached);
    }

    let tags = load_all_text_tags(game_dir).unwrap_or_default();
    let mut records: HashMap<String, DbrRecord> = HashMap::new();
    for (_, arz_rel, _, _) in EXPANSION_LAYERS {
        let arz_path = game_dir.join(arz_rel);
        if arz_path.is_file() {
            let _ = load_arz_records_where(
                &arz_path,
                |n| n.starts_with("records/ui/riftgatemap/"),
                &mut records,
            );
        }
    }

    let mut tex_entries: HashMap<String, Vec<u8>> = HashMap::new();
    for (_, _, _, ui_rel) in EXPANSION_LAYERS {
        let ui_path = game_dir.join(ui_rel);
        if ui_path.is_file() {
            let _ = load_arc_entries_where(
                &ui_path,
                |n| n.contains("riftgate_mapsection") && n.ends_with(".tex"),
                &mut tex_entries,
            );
        }
    }

    let mut section_records: Vec<(&String, &DbrRecord)> = records
        .iter()
        .filter(|(k, rec)| {
            k.contains("riftgate_mapsection")
                && rec
                    .first("templateName")
                    .is_some_and(|t| t.to_ascii_lowercase().contains("worldmapsection"))
        })
        .collect();
    section_records.sort_by_key(|(k, _)| extract_trailing_number(k));

    let mut raw_tiles: Vec<(String, i32, i32, u32, u32, String)> = Vec::new();
    let mut used_tex: HashSet<String> = HashSet::new();

    for (_, rec) in section_records {
        let Some(tex_raw) = rec.first("texture").filter(|s| !s.is_empty()) else {
            continue;
        };
        let tex_key = normalize_tex_key(tex_raw, "ui/");
        let Some(raw) = tex_entries.get(&tex_key) else {
            continue;
        };
        let x = rec.first_i32("xPosition").unwrap_or(0);
        let y = rec.first_i32("yPosition").unwrap_or(0);
        if let Ok((w, h, rgba)) = decode_tex_to_rgba(raw)
            && let Ok(png_bytes) = encode_rgba_png(w, h, &rgba)
        {
            let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
            used_tex.insert(tex_key.clone());
            raw_tiles.push((tex_key, x, y, w, h, format!("data:image/png;base64,{b64}")));
        }
    }

    if raw_tiles.is_empty() {
        let mut tile_keys: Vec<String> = tex_entries.keys().cloned().collect();
        tile_keys.sort_by_key(|k| extract_trailing_number(k));
        let mut cur_x = 0i32;
        for key in tile_keys {
            if let Some(raw) = tex_entries.get(&key)
                && let Ok((w, h, rgba)) = decode_tex_to_rgba(raw)
                && let Ok(png_bytes) = encode_rgba_png(w, h, &rgba)
            {
                let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
                raw_tiles.push((key, cur_x, 0, w, h, format!("data:image/png;base64,{b64}")));
                cur_x += w as i32;
            }
        }
    }

    let min_x = raw_tiles.iter().map(|t| t.1).min().unwrap_or(0);
    let min_y = raw_tiles.iter().map(|t| t.2).min().unwrap_or(0);
    let max_x = raw_tiles
        .iter()
        .map(|t| t.1 + t.3 as i32)
        .max()
        .unwrap_or(1024);
    let max_y = raw_tiles
        .iter()
        .map(|t| t.2 + t.4 as i32)
        .max()
        .unwrap_or(1024);

    let tiles: Vec<MapTileInfo> = raw_tiles
        .into_iter()
        .map(|(name, x, y, width, height, data_url)| MapTileInfo {
            name,
            x: x - min_x,
            y: y - min_y,
            width,
            height,
            data_url,
        })
        .collect();

    let canvas_width = (max_x - min_x).max(1);
    let canvas_height = (max_y - min_y).max(1);

    let mut pins = Vec::new();
    let mut seen_pins = HashSet::new();

    for (id, rec) in &records {
        let tpl = rec
            .first("templateName")
            .map(normalize_record_path)
            .unwrap_or_default();
        let is_shrine = id.contains("/devotionshrines/") || tpl.ends_with("shrineicon.tpl");
        let is_zone = id.contains("/locations/") && tpl.ends_with("zone.tpl");
        if !is_shrine && !is_zone {
            continue;
        }
        let Some(px) = rec.first_i32("WindowLocationX") else {
            continue;
        };
        let Some(py) = rec.first_i32("WindowLocationY") else {
            continue;
        };
        if !seen_pins.insert(id.clone()) {
            continue;
        }

        let fallback = id
            .rsplit('/')
            .next()
            .unwrap_or(id)
            .trim_end_matches(".dbr");
        let name = if is_zone {
            resolve_tag(
                &tags,
                rec.first("ZoneNameTag").or_else(|| rec.first("TeleportNameTag")),
                fallback,
            )
        } else {
            resolve_tag(
                &tags,
                rec.first("FileDescription").or_else(|| rec.first("rolloverTextTag")),
                fallback,
            )
        };

        pins.push(MapPin {
            id: id.clone(),
            name,
            kind: if is_shrine { "shrine" } else { "riftgate" }.to_string(),
            x: px - min_x,
            y: py - min_y,
        });
    }
    pins.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    let mut labels = Vec::new();
    if let Some(master) = records.get("records/ui/riftgatemap/riftgate_mastertable.dbr") {
        for i in 0..300 {
            let Some(tag) = master.first(&format!("labelTag{i}")).filter(|s| !s.is_empty()) else {
                continue;
            };
            let Some(lx) = master.first_i32(&format!("labelX{i}")) else {
                continue;
            };
            let Some(ly) = master.first_i32(&format!("labelY{i}")) else {
                continue;
            };
            let name = resolve_tag(&tags, Some(tag), "");
            if name.is_empty() || (name == tag && name.starts_with("tag")) {
                continue;
            }
            let primary = master
                .first(&format!("labelStyle{i}"))
                .is_some_and(|s| s.eq_ignore_ascii_case("Primary"));
            labels.push(MapLabel {
                name,
                primary,
                x: lx - min_x,
                y: ly - min_y,
            });
        }
    }

    let payload = WorldMapPayload {
        fingerprint,
        tiles,
        pins,
        labels,
        canvas_width,
        canvas_height,
    };

    if let Some(ref path) = cache_file
        && let Some(parent) = path.parent()
    {
        let _ = std::fs::create_dir_all(parent);
        if let Ok(bytes) = serde_json::to_vec(&payload) {
            let _ = crate::backup::atomic_write(path, &bytes);
        }
    }

    Ok(payload)
}

fn extract_trailing_number(s: &str) -> u32 {
    let stem = s
        .rsplit('/')
        .next()
        .unwrap_or(s)
        .trim_end_matches(".tex")
        .trim_end_matches(".dbr");
    let digits: String = stem
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse().unwrap_or(999)
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| crate::error::GdError::ValidationFailed(e.to_string()))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| crate::error::GdError::ValidationFailed(e.to_string()))?;
    }
    Ok(buf)
}

pub fn normalize_ui_path(path: &str) -> String {
    normalize_record_path(path)
}
