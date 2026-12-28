use std::collections::HashMap;
use std::path::Path;

use crate::error::{GdError, Result};
use crate::gamedata::normalize_record_path;

pub const EXPANSION_LAYERS: [(&str, &str, &str, &str); 4] = [
    (
        "Base Game",
        "database/database.arz",
        "resources/Text_EN.arc",
        "resources/UI.arc",
    ),
    (
        "Ashes of Malmouth",
        "gdx1/database/GDX1.arz",
        "gdx1/resources/Text_EN.arc",
        "gdx1/resources/UI.arc",
    ),
    (
        "Forgotten Gods",
        "gdx2/database/GDX2.arz",
        "gdx2/resources/Text_EN.arc",
        "gdx2/resources/UI.arc",
    ),
    (
        "Fangs of Asterkarn",
        "gdx3/database/GDX3.arz",
        "gdx3/resources/Text_EN.arc",
        "gdx3/resources/UI.arc",
    ),
];

pub const ITEM_ARC_LAYERS: [&str; 4] = [
    "resources/Items.arc",
    "gdx1/resources/Items.arc",
    "gdx2/resources/Items.arc",
    "gdx3/resources/Items.arc",
];

#[derive(Debug, Default, Clone)]
pub struct DbrRecord {
    pub fields: HashMap<String, Vec<String>>,
}

impl DbrRecord {
    pub fn first(&self, key: &str) -> Option<&str> {
        self.fields
            .get(key)
            .and_then(|v| v.first())
            .map(String::as_str)
    }

    pub fn all(&self, key: &str) -> &[String] {
        self.fields.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn first_u32(&self, key: &str) -> Option<u32> {
        self.first(key)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|f| *f >= 0.0)
            .map(|f| f as u32)
    }

    pub fn first_i32(&self, key: &str) -> Option<i32> {
        self.first(key)
            .and_then(|s| s.parse::<f64>().ok())
            .map(|f| f as i32)
    }

    pub fn first_f32(&self, key: &str) -> Option<f32> {
        self.first(key).and_then(|s| s.parse::<f32>().ok())
    }

    pub fn first_bool(&self, key: &str) -> bool {
        self.first(key).is_some_and(|v| v == "1")
    }
}

pub fn read_u16_le(data: &[u8], off: usize) -> Result<u16> {
    if off + 2 > data.len() {
        return Err(GdError::UnexpectedEof {
            offset: off,
            needed: 2,
        });
    }
    Ok(u16::from_le_bytes([data[off], data[off + 1]]))
}

pub fn read_u32_le(data: &[u8], off: usize) -> Result<u32> {
    if off + 4 > data.len() {
        return Err(GdError::UnexpectedEof {
            offset: off,
            needed: 4,
        });
    }
    Ok(u32::from_le_bytes([
        data[off],
        data[off + 1],
        data[off + 2],
        data[off + 3],
    ]))
}

pub fn load_arz_records_where<F>(
    path: &Path,
    predicate: F,
    out: &mut HashMap<String, DbrRecord>,
) -> Result<()>
where
    F: Fn(&str) -> bool,
{
    let data = std::fs::read(path)?;
    if data.len() < 24 {
        return Err(GdError::UnexpectedEof {
            offset: 0,
            needed: 24,
        });
    }
    let unknown = read_u16_le(&data, 0)?;
    let version = read_u16_le(&data, 2)?;
    if unknown != 2 || version != 3 {
        return Err(GdError::UnsupportedVersion {
            context: "ARZ archive",
            version: version as u32,
        });
    }
    let rec_start = read_u32_le(&data, 4)? as usize;
    let rec_num = read_u32_le(&data, 12)? as usize;
    let str_start = read_u32_le(&data, 16)? as usize;

    let mut pos = str_start;
    let str_count = read_u32_le(&data, pos)? as usize;
    pos += 4;
    let mut strings = Vec::with_capacity(str_count);
    for _ in 0..str_count {
        let len = read_u32_le(&data, pos)? as usize;
        pos += 4;
        if pos + len > data.len() {
            return Err(GdError::UnexpectedEof {
                offset: pos,
                needed: len,
            });
        }
        strings.push(String::from_utf8_lossy(&data[pos..pos + len]).into_owned());
        pos += len;
    }

    let mut rpos = rec_start;
    for _ in 0..rec_num {
        let str_id = read_u32_le(&data, rpos)? as usize;
        rpos += 4;
        let type_len = read_u32_le(&data, rpos)? as usize;
        rpos += 4 + type_len;
        let data_offset = read_u32_le(&data, rpos)? as usize;
        let len_comp = read_u32_le(&data, rpos + 4)? as usize;
        let len_decomp = read_u32_le(&data, rpos + 8)? as usize;
        rpos += 20;

        let Some(rec_name_raw) = strings.get(str_id) else {
            continue;
        };
        let rec_name = normalize_record_path(rec_name_raw);
        if !predicate(&rec_name) {
            continue;
        }
        let start = data_offset + 24;
        if start + len_comp > data.len() {
            continue;
        }
        let Ok(decompressed) =
            lz4_flex::block::decompress(&data[start..start + len_comp], len_decomp)
        else {
            continue;
        };

        let mut fields: HashMap<String, Vec<String>> = HashMap::new();
        let mut dpos = 0usize;
        while dpos + 8 <= decompressed.len() {
            let var_type = read_u16_le(&decompressed, dpos)?;
            let count = read_u16_le(&decompressed, dpos + 2)? as usize;
            let key_idx = read_u32_le(&decompressed, dpos + 4)? as usize;
            dpos += 8;
            if dpos + count * 4 > decompressed.len() {
                break;
            }
            let key = strings.get(key_idx).cloned().unwrap_or_default();
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                let raw = read_u32_le(&decompressed, dpos)?;
                dpos += 4;
                let val = match var_type {
                    0 => (raw as i32).to_string(),
                    1 => f32::from_bits(raw).to_string(),
                    2 => strings.get(raw as usize).cloned().unwrap_or_default(),
                    3 => {
                        if raw != 0 {
                            "1".to_string()
                        } else {
                            "0".to_string()
                        }
                    }
                    _ => raw.to_string(),
                };
                values.push(val);
            }
            fields.insert(key, values);
        }
        out.insert(rec_name, DbrRecord { fields });
    }
    Ok(())
}

pub fn load_arc_entries_where<F>(
    path: &Path,
    predicate: F,
    out: &mut HashMap<String, Vec<u8>>,
) -> Result<()>
where
    F: Fn(&str) -> bool,
{
    let data = std::fs::read(path)?;
    if data.len() < 28 {
        return Err(GdError::UnexpectedEof {
            offset: 0,
            needed: 28,
        });
    }
    let version = read_u32_le(&data, 4)?;
    if version != 3 {
        return Err(GdError::UnsupportedVersion {
            context: "ARC archive",
            version,
        });
    }
    let num_files = read_u32_le(&data, 8)? as usize;
    let num_parts = read_u32_le(&data, 12)? as usize;
    let size_records = read_u32_le(&data, 16)? as usize;
    let size_strings = read_u32_le(&data, 20)? as usize;
    let offset_records = read_u32_le(&data, 24)? as usize;

    let mut parts = Vec::with_capacity(num_parts);
    for i in 0..num_parts {
        let p = offset_records + i * 12;
        parts.push((
            read_u32_le(&data, p)? as usize,
            read_u32_le(&data, p + 4)? as usize,
            read_u32_le(&data, p + 8)? as usize,
        ));
    }

    let str_base = offset_records + size_records;
    let toc_base = str_base + size_strings;

    for i in 0..num_files {
        let t = toc_base + i * 44;
        if t + 44 > data.len() {
            break;
        }
        let entry_type = read_u32_le(&data, t)?;
        let entry_offset = read_u32_le(&data, t + 4)? as usize;
        let len_comp = read_u32_le(&data, t + 8)? as usize;
        let len_decomp = read_u32_le(&data, t + 12)? as usize;
        let part_count = read_u32_le(&data, t + 28)? as usize;
        let part_index = read_u32_le(&data, t + 32)? as usize;
        let len_str = read_u32_le(&data, t + 36)? as usize;
        let off_str = read_u32_le(&data, t + 40)? as usize;

        if str_base + off_str + len_str > data.len() {
            continue;
        }
        let raw_name =
            String::from_utf8_lossy(&data[str_base + off_str..str_base + off_str + len_str]);
        let filename = normalize_record_path(&raw_name);
        if !predicate(&filename) {
            continue;
        }

        let mut content = Vec::with_capacity(len_decomp);
        if entry_type == 1 && len_comp == len_decomp {
            if entry_offset + len_decomp <= data.len() {
                content.extend_from_slice(&data[entry_offset..entry_offset + len_decomp]);
            }
        } else {
            for p_idx in part_index..part_index.saturating_add(part_count) {
                let Some(&(p_off, p_comp, p_decomp)) = parts.get(p_idx) else {
                    break;
                };
                if p_off + p_comp > data.len() {
                    break;
                }
                if p_comp == p_decomp {
                    content.extend_from_slice(&data[p_off..p_off + p_decomp]);
                } else if let Ok(chunk) =
                    lz4_flex::block::decompress(&data[p_off..p_off + p_comp], p_decomp)
                {
                    content.extend_from_slice(&chunk);
                }
            }
        }
        out.insert(filename, content);
    }
    Ok(())
}

pub fn load_all_text_tags(game_dir: &Path) -> Result<HashMap<String, String>> {
    let mut raw_files = HashMap::new();
    for (_, _, arc_rel, _) in EXPANSION_LAYERS {
        let arc_path = game_dir.join(arc_rel);
        if arc_path.is_file() {
            let _ = load_arc_entries_where(&arc_path, |name| name.ends_with(".txt"), &mut raw_files);
        }
    }
    let mut tags = HashMap::new();
    for content in raw_files.values() {
        let text = String::from_utf8_lossy(content);
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                tags.insert(k.trim().to_string(), clean_gd_tag_text(v.trim()));
            }
        }
    }
    Ok(tags)
}

pub fn clean_gd_tag_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' && chars.peek() == Some(&'^') {
            let mut token = String::new();
            for inner in chars.by_ref() {
                if inner == '}' {
                    break;
                }
                token.push(inner);
            }
            if token == "^n" {
                out.push('\n');
            }
        } else if c == '^' {
            let _ = chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

pub fn resolve_tag(tags: &HashMap<String, String>, tag: Option<&str>, fallback: &str) -> String {
    if let Some(t) = tag {
        let trimmed = t.trim();
        if let Some(val) = tags.get(trimmed) {
            return val.clone();
        }
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    fallback.to_string()
}

pub fn compute_game_dir_fingerprint(game_dir: &Path) -> String {
    let mut parts = Vec::new();
    for (_, arz_rel, arc_rel, _) in EXPANSION_LAYERS {
        for rel in [arz_rel, arc_rel] {
            let p = game_dir.join(rel);
            if let Ok(meta) = std::fs::metadata(&p) {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                parts.push(format!("{rel}:{}:{mtime}", meta.len()));
            }
        }
    }
    crate::discovery::sha256_hex(parts.join("|").as_bytes())
}

pub fn decode_tex_to_rgba(tex_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    if tex_bytes.len() < 12 + 128 {
        return Err(GdError::UnexpectedEof {
            offset: 0,
            needed: 140,
        });
    }
    let dds_size = read_u32_le(tex_bytes, 8)? as usize;
    let dds_end = (12 + dds_size).min(tex_bytes.len());
    let dds = &tex_bytes[12..dds_end];
    if dds.len() < 128 {
        return Err(GdError::UnexpectedEof {
            offset: 12,
            needed: 128,
        });
    }
    let is_reversed_mips = &dds[0..4] == b"DDSR";
    let height = read_u32_le(dds, 12)?;
    let width = read_u32_le(dds, 16)?;
    let pf_flags = read_u32_le(dds, 80)?;
    let fourcc = &dds[84..88];
    let rgb_bit_count = read_u32_le(dds, 88)?;
    let r_mask = read_u32_le(dds, 92)?;
    let raw_pixels = &dds[128..];

    let top_level_len = if (pf_flags & 0x4) != 0 {
        let block_bytes = match fourcc {
            b"DXT1" => 8usize,
            b"DXT3" | b"DXT5" => 16usize,
            _ => 0usize,
        };
        (width as usize).div_ceil(4) * (height as usize).div_ceil(4) * block_bytes
    } else if rgb_bit_count == 32 {
        (width as usize) * (height as usize) * 4
    } else if rgb_bit_count == 24 {
        (width as usize) * (height as usize) * 3
    } else {
        0
    };

    // Grim Dawn DDSR textures store mipmaps smallest-to-largest, so the full-res mip sits at the end.
    let pixel_data = if is_reversed_mips && top_level_len > 0 && raw_pixels.len() >= top_level_len {
        &raw_pixels[raw_pixels.len() - top_level_len..]
    } else {
        raw_pixels
    };

    let rgba = if (pf_flags & 0x4) != 0 {
        match fourcc {
            b"DXT1" => decode_dxt1(pixel_data, width as usize, height as usize),
            b"DXT3" => decode_dxt3(pixel_data, width as usize, height as usize),
            b"DXT5" => decode_dxt5(pixel_data, width as usize, height as usize),
            _ => {
                return Err(GdError::ValidationFailed(format!(
                    "Unsupported DDS FourCC: {:?}",
                    String::from_utf8_lossy(fourcc)
                )));
            }
        }
    } else if rgb_bit_count == 32 {
        let mut out = vec![0u8; (width * height * 4) as usize];
        let is_bgra = r_mask == 0x00ff_0000;
        for (dst, src) in out.chunks_exact_mut(4).zip(pixel_data.chunks_exact(4)) {
            if is_bgra {
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
                dst[3] = src[3];
            } else {
                dst.copy_from_slice(src);
            }
        }
        out
    } else if rgb_bit_count == 24 {
        let mut out = vec![0u8; (width * height * 4) as usize];
        let is_bgr = r_mask == 0x00ff_0000;
        for (dst, src) in out.chunks_exact_mut(4).zip(pixel_data.chunks_exact(3)) {
            if is_bgr {
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
            } else {
                dst[0] = src[0];
                dst[1] = src[1];
                dst[2] = src[2];
            }
            dst[3] = 255;
        }
        out
    } else {
        return Err(GdError::ValidationFailed(format!(
            "Unsupported uncompressed DDS bit depth: {rgb_bit_count}"
        )));
    };

    Ok((width, height, rgba))
}

pub fn encode_rgba_png_data_url(width: u32, height: u32, rgba: &[u8]) -> Result<String> {
    use base64::Engine;
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| GdError::ValidationFailed(e.to_string()))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| GdError::ValidationFailed(e.to_string()))?;
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(&buf);
    Ok(format!("data:image/png;base64,{b64}"))
}

pub fn normalize_tex_key(raw: &str, strip_prefix: &str) -> String {
    let norm = normalize_record_path(raw);
    let stripped = norm.strip_prefix(strip_prefix).unwrap_or(&norm);
    stripped.to_string()
}

pub fn load_tex_icons_as_data_urls(
    game_dir: &Path,
    arc_rels: &[&str],
    wanted_keys: &std::collections::HashSet<String>,
) -> HashMap<String, String> {
    load_tex_icons_with_dims(game_dir, arc_rels, wanted_keys)
        .into_iter()
        .map(|(k, (_, _, url))| (k, url))
        .collect()
}

pub fn load_tex_icons_with_dims(
    game_dir: &Path,
    arc_rels: &[&str],
    wanted_keys: &std::collections::HashSet<String>,
) -> HashMap<String, (u32, u32, String)> {
    if wanted_keys.is_empty() {
        return HashMap::new();
    }
    let mut raw_tex: HashMap<String, Vec<u8>> = HashMap::new();
    for rel in arc_rels {
        let p = game_dir.join(rel);
        if p.is_file() {
            let _ = load_arc_entries_where(&p, |name| wanted_keys.contains(name), &mut raw_tex);
        }
    }
    let mut out = HashMap::new();
    for (k, bytes) in raw_tex {
        if let Ok((w, h, rgba)) = decode_tex_to_rgba(&bytes)
            && let Ok(url) = encode_rgba_png_data_url(w, h, &rgba)
        {
            out.insert(k, (w, h, url));
        }
    }
    out
}

pub fn load_tex_dims_only(
    game_dir: &Path,
    arc_rels: &[&str],
    wanted_keys: &std::collections::HashSet<String>,
) -> HashMap<String, (u32, u32)> {
    if wanted_keys.is_empty() {
        return HashMap::new();
    }
    let mut raw_tex: HashMap<String, Vec<u8>> = HashMap::new();
    for rel in arc_rels {
        let p = game_dir.join(rel);
        if p.is_file() {
            let _ = load_arc_entries_where(&p, |name| wanted_keys.contains(name), &mut raw_tex);
        }
    }
    let mut out = HashMap::new();
    for (k, bytes) in raw_tex {
        if bytes.len() >= 12 + 20
            && let Ok(h) = read_u32_le(&bytes, 12 + 12)
            && let Ok(w) = read_u32_le(&bytes, 12 + 16)
        {
            out.insert(k, (w, h));
        }
    }
    out
}

pub fn load_tex_cropped_thumbnails_as_data_urls(
    game_dir: &Path,
    arc_rels: &[&str],
    wanted_keys: &std::collections::HashSet<String>,
    crop_x: u32,
    crop_y: u32,
    crop_size: u32,
    out_size: u32,
) -> HashMap<String, String> {
    if wanted_keys.is_empty() || out_size == 0 {
        return HashMap::new();
    }
    let mut raw_tex: HashMap<String, Vec<u8>> = HashMap::new();
    for rel in arc_rels {
        let p = game_dir.join(rel);
        if p.is_file() {
            let _ = load_arc_entries_where(&p, |name| wanted_keys.contains(name), &mut raw_tex);
        }
    }
    let mut out = HashMap::new();
    for (k, bytes) in raw_tex {
        if let Ok((w, h, rgba)) = decode_tex_to_rgba(&bytes) {
            let cx = crop_x.min(w.saturating_sub(1));
            let cy = crop_y.min(h.saturating_sub(1));
            let cw = crop_size.min(w.saturating_sub(cx)).max(1);
            let ch = crop_size.min(h.saturating_sub(cy)).max(1);
            let side = cw.min(ch);
            let thumb = downsample_square_rgba(&rgba, w, h, cx, cy, side, out_size);
            if let Ok(url) = encode_rgba_png_data_url(out_size, out_size, &thumb) {
                out.insert(k, url);
            }
        }
    }
    out
}

pub fn load_tex_resized_as_data_urls(
    game_dir: &Path,
    arc_rels: &[&str],
    wanted_keys: &std::collections::HashSet<String>,
    max_w: u32,
    max_h: u32,
) -> HashMap<String, String> {
    if wanted_keys.is_empty() || max_w == 0 || max_h == 0 {
        return HashMap::new();
    }
    let mut raw_tex: HashMap<String, Vec<u8>> = HashMap::new();
    for rel in arc_rels {
        let p = game_dir.join(rel);
        if p.is_file() {
            let _ = load_arc_entries_where(&p, |name| wanted_keys.contains(name), &mut raw_tex);
        }
    }
    let mut out = HashMap::new();
    for (k, bytes) in raw_tex {
        if let Ok((w, h, rgba)) = decode_tex_to_rgba(&bytes) {
            let scale = (max_w as f32 / w.max(1) as f32).min(max_h as f32 / h.max(1) as f32).min(1.0);
            let out_w = ((w as f32 * scale).round() as u32).max(1);
            let out_h = ((h as f32 * scale).round() as u32).max(1);
            let resized = downsample_rect_rgba(&rgba, w, h, 0, 0, w, h, out_w, out_h);
            if let Ok(url) = encode_rgba_png_data_url(out_w, out_h, &resized) {
                out.insert(k, url);
            }
        }
    }
    out
}

fn downsample_square_rgba(
    rgba: &[u8],
    src_w: u32,
    src_h: u32,
    crop_x: u32,
    crop_y: u32,
    crop_side: u32,
    out_size: u32,
) -> Vec<u8> {
    downsample_rect_rgba(rgba, src_w, src_h, crop_x, crop_y, crop_side, crop_side, out_size, out_size)
}

fn downsample_rect_rgba(
    rgba: &[u8],
    src_w: u32,
    src_h: u32,
    crop_x: u32,
    crop_y: u32,
    crop_w: u32,
    crop_h: u32,
    out_w: u32,
    out_h: u32,
) -> Vec<u8> {
    let mut dst = vec![0u8; (out_w * out_h * 4) as usize];
    for dy in 0..out_h {
        let sy0 = crop_y + (dy * crop_h) / out_h;
        let sy1 = (crop_y + ((dy + 1) * crop_h) / out_h).max(sy0 + 1).min(src_h);
        for dx in 0..out_w {
            let sx0 = crop_x + (dx * crop_w) / out_w;
            let sx1 = (crop_x + ((dx + 1) * crop_w) / out_w).max(sx0 + 1).min(src_w);
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut a = 0u32;
            let mut count = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let idx = ((sy * src_w + sx) * 4) as usize;
                    r += rgba[idx] as u32;
                    g += rgba[idx + 1] as u32;
                    b += rgba[idx + 2] as u32;
                    a += rgba[idx + 3] as u32;
                    count += 1;
                }
            }
            let out_idx = ((dy * out_w + dx) * 4) as usize;
            if count > 0 {
                dst[out_idx] = (r / count) as u8;
                dst[out_idx + 1] = (g / count) as u8;
                dst[out_idx + 2] = (b / count) as u8;
                dst[out_idx + 3] = (a / count) as u8;
            }
        }
    }
    dst
}

fn unpack_rgb565(c: u16) -> [u8; 3] {
    let r = (((c >> 11) & 0x1f) as u32 * 255 / 31) as u8;
    let g = (((c >> 5) & 0x3f) as u32 * 255 / 63) as u8;
    let b = ((c & 0x1f) as u32 * 255 / 31) as u8;
    [r, g, b]
}

fn dxt_color_palette(c0: u16, c1: u16, allow_transparent: bool) -> [[u8; 4]; 4] {
    let a = unpack_rgb565(c0);
    let b = unpack_rgb565(c1);
    let p0 = [a[0], a[1], a[2], 255];
    let p1 = [b[0], b[1], b[2], 255];
    if c0 > c1 || !allow_transparent {
        let p2 = [
            ((2 * a[0] as u32 + b[0] as u32) / 3) as u8,
            ((2 * a[1] as u32 + b[1] as u32) / 3) as u8,
            ((2 * a[2] as u32 + b[2] as u32) / 3) as u8,
            255,
        ];
        let p3 = [
            ((a[0] as u32 + 2 * b[0] as u32) / 3) as u8,
            ((a[1] as u32 + 2 * b[1] as u32) / 3) as u8,
            ((a[2] as u32 + 2 * b[2] as u32) / 3) as u8,
            255,
        ];
        [p0, p1, p2, p3]
    } else {
        let p2 = [
            ((a[0] as u32 + b[0] as u32) / 2) as u8,
            ((a[1] as u32 + b[1] as u32) / 2) as u8,
            ((a[2] as u32 + b[2] as u32) / 2) as u8,
            255,
        ];
        [p0, p1, p2, [0, 0, 0, 0]]
    }
}

fn decode_dxt1(data: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    let bx_count = width.div_ceil(4);
    let by_count = height.div_ceil(4);
    let mut off = 0usize;
    for by in 0..by_count {
        for bx in 0..bx_count {
            if off + 8 > data.len() {
                return out;
            }
            let c0 = u16::from_le_bytes([data[off], data[off + 1]]);
            let c1 = u16::from_le_bytes([data[off + 2], data[off + 3]]);
            let bits = u32::from_le_bytes([data[off + 4], data[off + 5], data[off + 6], data[off + 7]]);
            off += 8;
            let pal = dxt_color_palette(c0, c1, true);
            for py in 0..4 {
                let y = by * 4 + py;
                if y >= height {
                    continue;
                }
                for px in 0..4 {
                    let x = bx * 4 + px;
                    if x >= width {
                        continue;
                    }
                    let idx = ((bits >> (2 * (py * 4 + px))) & 0x3) as usize;
                    let dst = (y * width + x) * 4;
                    out[dst..dst + 4].copy_from_slice(&pal[idx]);
                }
            }
        }
    }
    out
}

fn decode_dxt3(data: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    let bx_count = width.div_ceil(4);
    let by_count = height.div_ceil(4);
    let mut off = 0usize;
    for by in 0..by_count {
        for bx in 0..bx_count {
            if off + 16 > data.len() {
                return out;
            }
            let alpha_bytes = &data[off..off + 8];
            let c0 = u16::from_le_bytes([data[off + 8], data[off + 9]]);
            let c1 = u16::from_le_bytes([data[off + 10], data[off + 11]]);
            let bits = u32::from_le_bytes([
                data[off + 12],
                data[off + 13],
                data[off + 14],
                data[off + 15],
            ]);
            off += 16;
            let pal = dxt_color_palette(c0, c1, false);
            for py in 0..4 {
                let y = by * 4 + py;
                if y >= height {
                    continue;
                }
                let alpha_row = u16::from_le_bytes([alpha_bytes[py * 2], alpha_bytes[py * 2 + 1]]);
                for px in 0..4 {
                    let x = bx * 4 + px;
                    if x >= width {
                        continue;
                    }
                    let idx = ((bits >> (2 * (py * 4 + px))) & 0x3) as usize;
                    let a4 = ((alpha_row >> (4 * px)) & 0xf) as u8;
                    let dst = (y * width + x) * 4;
                    out[dst..dst + 3].copy_from_slice(&pal[idx][..3]);
                    out[dst + 3] = (a4 << 4) | a4;
                }
            }
        }
    }
    out
}

fn decode_dxt5(data: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    let bx_count = width.div_ceil(4);
    let by_count = height.div_ceil(4);
    let mut off = 0usize;
    for by in 0..by_count {
        for bx in 0..bx_count {
            if off + 16 > data.len() {
                return out;
            }
            let a0 = data[off];
            let a1 = data[off + 1];
            let mut a_pal = [0u8; 8];
            a_pal[0] = a0;
            a_pal[1] = a1;
            if a0 > a1 {
                for i in 1..=6 {
                    a_pal[i + 1] = (((7 - i) as u32 * a0 as u32 + i as u32 * a1 as u32) / 7) as u8;
                }
            } else {
                for i in 1..=4 {
                    a_pal[i + 1] = (((5 - i) as u32 * a0 as u32 + i as u32 * a1 as u32) / 5) as u8;
                }
                a_pal[6] = 0;
                a_pal[7] = 255;
            }
            let mut a_bits = 0u64;
            for i in 0..6 {
                a_bits |= (data[off + 2 + i] as u64) << (8 * i);
            }
            let c0 = u16::from_le_bytes([data[off + 8], data[off + 9]]);
            let c1 = u16::from_le_bytes([data[off + 10], data[off + 11]]);
            let bits = u32::from_le_bytes([
                data[off + 12],
                data[off + 13],
                data[off + 14],
                data[off + 15],
            ]);
            off += 16;
            let pal = dxt_color_palette(c0, c1, false);
            for py in 0..4 {
                let y = by * 4 + py;
                if y >= height {
                    continue;
                }
                for px in 0..4 {
                    let x = bx * 4 + px;
                    if x >= width {
                        continue;
                    }
                    let bit_i = py * 4 + px;
                    let idx = ((bits >> (2 * bit_i)) & 0x3) as usize;
                    let a_idx = ((a_bits >> (3 * bit_i)) & 0x7) as usize;
                    let dst = (y * width + x) * 4;
                    out[dst..dst + 3].copy_from_slice(&pal[idx][..3]);
                    out[dst + 3] = a_pal[a_idx];
                }
            }
        }
    }
    out
}
