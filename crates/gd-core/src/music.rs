use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::archive::{read_u32_le};
use crate::error::{GdError, Result};
use crate::gamedata::normalize_record_path;

pub const SOUND_ARC_LAYERS: [(&str, &str); 4] = [
    ("Base Game", "resources/Sound.arc"),
    ("Ashes of Malmouth", "gdx1/resources/Sound.arc"),
    ("Forgotten Gods", "gdx2/resources/Sound.arc"),
    ("Fangs of Asterkarn", "gdx3/resources/Sound.arc"),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicTrack {
    pub id: String,
    pub title: String,
    pub expansion: String,
    pub arc_rel: String,
    pub entry_name: String,
    pub size_bytes: u32,
    pub is_stinger: bool,
}

struct ArcHeader {
    num_files: usize,
    num_parts: usize,
    size_records: usize,
    size_strings: usize,
    offset_records: usize,
}

fn read_arc_header(file: &mut File) -> Result<ArcHeader> {
    let mut hdr = [0u8; 28];
    file.seek(SeekFrom::Start(0))?;
    file.read_exact(&mut hdr)?;
    if &hdr[0..3] != b"ARC" {
        return Err(GdError::ValidationFailed("Invalid ARC archive header".to_string()));
    }
    let version = read_u32_le(&hdr, 4)?;
    if version != 3 {
        return Err(GdError::UnsupportedVersion {
            context: "ARC archive",
            version,
        });
    }
    Ok(ArcHeader {
        num_files: read_u32_le(&hdr, 8)? as usize,
        num_parts: read_u32_le(&hdr, 12)? as usize,
        size_records: read_u32_le(&hdr, 16)? as usize,
        size_strings: read_u32_le(&hdr, 20)? as usize,
        offset_records: read_u32_le(&hdr, 24)? as usize,
    })
}

pub fn list_music_tracks(game_dir: &Path) -> Result<Vec<MusicTrack>> {
    let mut tracks = Vec::new();
    for (expansion, arc_rel) in SOUND_ARC_LAYERS {
        let arc_path = game_dir.join(arc_rel);
        if !arc_path.is_file() {
            continue;
        }
        let mut file = File::open(&arc_path)?;
        let hdr = read_arc_header(&mut file)?;

        let str_base = (hdr.offset_records + hdr.size_records) as u64;
        file.seek(SeekFrom::Start(str_base))?;
        let mut sdata = vec![0u8; hdr.size_strings];
        file.read_exact(&mut sdata)?;
        let mut tdata = vec![0u8; hdr.num_files * 44];
        file.read_exact(&mut tdata)?;

        let mut layer_tracks = Vec::new();
        for i in 0..hdr.num_files {
            let t = i * 44;
            let len_decomp = read_u32_le(&tdata, t + 12)?;
            let len_str = read_u32_le(&tdata, t + 36)? as usize;
            let off_str = read_u32_le(&tdata, t + 40)? as usize;
            if off_str + len_str > sdata.len() {
                continue;
            }
            let raw_name = String::from_utf8_lossy(&sdata[off_str..off_str + len_str]).into_owned();
            let norm = normalize_record_path(&raw_name);
            if !norm.starts_with("music/") || !norm.ends_with(".ogg") {
                continue;
            }
            let is_stinger = is_stinger_track(&norm, len_decomp);
            let title = format_track_title(&norm, expansion);
            layer_tracks.push(MusicTrack {
                id: format!("{arc_rel}::{norm}"),
                title,
                expansion: expansion.to_string(),
                arc_rel: arc_rel.to_string(),
                entry_name: norm,
                size_bytes: len_decomp,
                is_stinger,
            });
        }
        layer_tracks.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        tracks.extend(layer_tracks);
    }
    Ok(tracks)
}

pub fn extract_music_track_bytes(
    game_dir: &Path,
    arc_rel: &str,
    entry_name: &str,
) -> Result<Vec<u8>> {
    let valid_layer = SOUND_ARC_LAYERS
        .iter()
        .find(|(_, rel)| rel.eq_ignore_ascii_case(arc_rel))
        .map(|(_, rel)| *rel)
        .ok_or_else(|| GdError::ValidationFailed(format!("Unknown sound archive '{arc_rel}'.")))?;

    let target = normalize_record_path(entry_name);
    let arc_path = game_dir.join(valid_layer);
    let mut file = File::open(&arc_path)?;
    let hdr = read_arc_header(&mut file)?;

    file.seek(SeekFrom::Start(hdr.offset_records as u64))?;
    let mut pdata = vec![0u8; hdr.size_records];
    file.read_exact(&mut pdata)?;
    let mut sdata = vec![0u8; hdr.size_strings];
    file.read_exact(&mut sdata)?;
    let mut tdata = vec![0u8; hdr.num_files * 44];
    file.read_exact(&mut tdata)?;

    for i in 0..hdr.num_files {
        let t = i * 44;
        let len_str = read_u32_le(&tdata, t + 36)? as usize;
        let off_str = read_u32_le(&tdata, t + 40)? as usize;
        if off_str + len_str > sdata.len() {
            continue;
        }
        let raw_name = String::from_utf8_lossy(&sdata[off_str..off_str + len_str]);
        if normalize_record_path(&raw_name) != target {
            continue;
        }

        let entry_type = read_u32_le(&tdata, t)?;
        let entry_offset = read_u32_le(&tdata, t + 4)? as u64;
        let len_comp = read_u32_le(&tdata, t + 8)? as usize;
        let len_decomp = read_u32_le(&tdata, t + 12)? as usize;
        let part_count = read_u32_le(&tdata, t + 28)? as usize;
        let part_index = read_u32_le(&tdata, t + 32)? as usize;

        let mut content = Vec::with_capacity(len_decomp);
        if entry_type == 1 && len_comp == len_decomp {
            file.seek(SeekFrom::Start(entry_offset))?;
            content.resize(len_decomp, 0);
            file.read_exact(&mut content)?;
        } else {
            let mut comp_buf = Vec::new();
            for p_idx in part_index..part_index.saturating_add(part_count) {
                if p_idx >= hdr.num_parts {
                    break;
                }
                let p = p_idx * 12;
                let p_off = read_u32_le(&pdata, p)? as u64;
                let p_comp = read_u32_le(&pdata, p + 4)? as usize;
                let p_decomp = read_u32_le(&pdata, p + 8)? as usize;
                file.seek(SeekFrom::Start(p_off))?;
                comp_buf.resize(p_comp, 0);
                file.read_exact(&mut comp_buf)?;
                if p_comp == p_decomp {
                    content.extend_from_slice(&comp_buf);
                } else {
                    let chunk = lz4_flex::block::decompress(&comp_buf, p_decomp).map_err(|e| {
                        GdError::ValidationFailed(format!("LZ4 audio decompress failed: {e}"))
                    })?;
                    content.extend_from_slice(&chunk);
                }
            }
        }
        return Ok(content);
    }

    Err(GdError::ValidationFailed(format!(
        "Music track '{entry_name}' not found in '{arc_rel}'."
    )))
}

pub fn export_music_track(
    game_dir: &Path,
    arc_rel: &str,
    entry_name: &str,
    dest_path: &Path,
) -> Result<usize> {
    let bytes = extract_music_track_bytes(game_dir, arc_rel, entry_name)?;
    crate::backup::atomic_write(dest_path, &bytes)?;
    Ok(bytes.len())
}

fn is_stinger_track(norm_name: &str, size_bytes: u32) -> bool {
    size_bytes < 1_500_000
        || norm_name.contains("stinger")
        || norm_name.contains("defeat")
        || norm_name.contains("victory")
        || norm_name.contains("_trans")
        || norm_name.contains("_intro")
}

fn format_track_title(norm_name: &str, expansion: &str) -> String {
    let stem = norm_name
        .strip_prefix("music/")
        .unwrap_or(norm_name)
        .strip_suffix(".ogg")
        .unwrap_or(norm_name);

    let stripped = stem
        .strip_prefix("gdx_ost_")
        .or_else(|| stem.strip_prefix("gd_ost2_"))
        .or_else(|| stem.strip_prefix("gdx2_"))
        .or_else(|| stem.strip_prefix("gdx3_"))
        .or_else(|| stem.strip_prefix("music_"))
        .unwrap_or(stem);

    let mut spaced = stripped.replace(['_', '-'], " ");
    let replacements = [
        ("titlescreen", "title screen"),
        ("finalboss", "final boss"),
        ("miniboss", "mini boss"),
        ("dreadwastes", "dread wastes"),
        ("frozenwastes", "frozen wastes"),
        ("hotsprings", "hot springs"),
        ("icecave", "ice cave"),
        ("kurntown", "kurn town"),
        ("lonelymoonremaster", "lonely moon remaster"),
        ("mountainpeak", "mountain peak"),
        ("thedread", "the dread"),
        ("verdantvalley", "verdant valley"),
        ("witchgodcamp", "witch god camp"),
        ("bonebleach", "bonebleach"),
        ("ambienttrack1", "ambient track 1"),
        ("ambientloop", "ambient loop"),
        ("introamb", "intro ambient"),
        ("playerdeath", "player death"),
        ("notail", "no tail"),
        ("stage1", "stage 1"),
        ("stage2", "stage 2"),
        ("stage3", "stage 3"),
        ("phase1to2", "phase 1 to 2"),
        ("phase2to3", "phase 2 to 3"),
        ("phase1", "phase 1"),
        ("phase2", "phase 2"),
        ("phase3", "phase 3"),
        ("1to2", "1 to 2"),
        ("2to3", "2 to 3"),
        ("gdx1", "aom"),
        ("gdx2", "fg"),
        ("gdx3", "foa"),
        ("region001a", "cairn region 1"),
        ("loggy", "loghorrean"),
    ];
    for (from, to) in replacements {
        spaced = spaced.replace(from, to);
    }

    let titled: Vec<String> = spaced
        .split_whitespace()
        .map(|w| match w {
            "aom" => "AoM".to_string(),
            "fg" => "FG".to_string(),
            "foa" => "FoA".to_string(),
            "med" => "Medium".to_string(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect();
    let title = titled.join(" ");
    if title.eq_ignore_ascii_case("Title Screen") && expansion != "Base Game" {
        format!("Title Screen ({expansion})")
    } else {
        title
    }
}
