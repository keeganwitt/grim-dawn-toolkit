# Game Data Archives & Texture Specifications (`.arz`, `.arc`, `.tex`)

Reference implementations:
- [`crates/gd-core/src/archive.rs`](../../crates/gd-core/src/archive.rs)
- [`crates/gd-core/src/gamedata.rs`](../../crates/gd-core/src/gamedata.rs)
- [`crates/gd-core/src/reference.rs`](../../crates/gd-core/src/reference.rs)
- [`crates/gd-core/src/worldmap.rs`](../../crates/gd-core/src/worldmap.rs)

Grim Dawn Toolkit reads **all** game metadata, databases, icons, maps, and 3D assets directly from the user's local Grim Dawn installation—no external web scraping is used.

---

## 1. Expansion Layering Order

Every archive type is loaded in strict base-to-expansion override order (later layers overwrite earlier keys):

| Layer | Database (`.arz`) | Localization | UI Assets | Item Assets | Creature Meshes |
| --- | --- | --- | --- | --- | --- |
| Base Game | `database/database.arz` | `resources/Text_EN.arc` | `resources/UI.arc` | `resources/Items.arc` | `resources/Creatures.arc` |
| Ashes of Malmouth | `gdx1/database/GDX1.arz` | `gdx1/resources/Text_EN.arc` | `gdx1/resources/UI.arc` | `gdx1/resources/Items.arc` | `gdx1/resources/Creatures.arc` |
| Forgotten Gods | `gdx2/database/GDX2.arz` | `gdx2/resources/Text_EN.arc` | `gdx2/resources/UI.arc` | `gdx2/resources/Items.arc` | `gdx2/resources/Creatures.arc` |
| Fangs of Asterkarn | `gdx3/database/GDX3.arz` | `gdx3/resources/Text_EN.arc` | `gdx3/resources/UI.arc` | `gdx3/resources/Items.arc` | `gdx3/resources/Creatures.arc` |

All record and asset paths are normalized to lowercase forward-slash form (`normalize_record_path`). Users may have any subset of expansions installed; missing layers are silently skipped.

---

## 2. Database Archives (`.arz`)

Little-endian binary database storing LZ4-compressed `.dbr` records plus a shared string table.

### Header (24 bytes)
| Offset | Type | Meaning |
| --- | --- | --- |
| `0` | `u16` | Magic / format flag (`2`) |
| `2` | `u16` | Version (`3`) |
| `4` | `u32` | `rec_start` — byte offset of record table |
| `8` | `u32` | `rec_size` — byte size of record table |
| `12` | `u32` | `rec_num` — number of `.dbr` records |
| `16` | `u32` | `str_start` — byte offset of string table |
| `20` | `u32` | `str_size` — byte size of string table |

### String Table (at `str_start`)
- `str_count: u32`, followed by `str_count` length-prefixed UTF-8/ASCII strings (`len: u32`, `bytes[len]`).

### Record Table (at `rec_start`, `rec_num` entries)
```text
str_id      : u32             // index into string table for record path
type_len    : u32
type_bytes  : [u8; type_len]
data_offset : u32             // actual file offset is data_offset + 24
len_comp    : u32
len_decomp  : u32
timestamp   : [u8; 8]
```

### Decompressed Record Stream (LZ4 block)
Repeated until end of buffer:
```text
var_type : u16     // 0 = i32, 1 = f32, 2 = string table index, 3 = bool (u32 != 0)
count    : u16     // number of 4-byte values
key_idx  : u32     // field name index in string table
values   : [u32; count]
```

### Key `.dbr` Interpretation Notes
- **Skill Trees (`_classtree_classXX.dbr`):**
  - Grim Dawn spells dependency fields `skillDependancy` / `skillDependancyAll` (with an `a`).
  - Buff wrapper skills store `skillTier` and bitmap fields on the referenced `buffSkillName` record.
  - `Skill_Modifier` and `Skill_Transmuter` records often omit `skillDependancy` and implicitly attach to the immediately preceding base skill in `_classtree_classXX.dbr`.
  - Duplicate placeholder `passive2.dbr` entries must be deduplicated when parsing trees.
- **Items & Affixes:**
  - Armor rating field is `defensiveProtection` (falling back to `armorProtection`).
  - Affix display names live under `records/items/lootaffixes/` (`prefix/` vs `suffix/`) in `lootRandomizerName`.
- **Monsters vs. Shattered Realm:**
  - Campaign monsters live under `records/creatures/enemies/`.
  - Shattered Realm monsters live separately under `records/endlessdungeon/creatures/enemies/` and are indexed and displayed independently with shard scaling.
- **World Map (`records/ui/riftgatemap/`):**
  - `riftgate_mapsection*.dbr` (`worldmapsection.tpl`) provides exact `xPosition`, `yPosition`, and `texture` for stitching all 19 map tiles into a continuous canvas.
  - `locations/riftgatemap*.dbr` (`zone.tpl`) provides Riftgate `WindowLocationX`/`WindowLocationY` and `ZoneNameTag`.
  - `devotionshrines/*.dbr` (`shrineicon.tpl`) provides Devotion Shrine `WindowLocationX`/`WindowLocationY` and `FileDescription`.
  - `riftgate_mastertable.dbr` provides region labels (`labelTagN`, `labelXN`, `labelYN`, `labelStyleN`).

---

## 3. Asset Archives (`.arc`, Version 3)

### Header (28 bytes)
| Offset | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Magic (`"ARC\0"`) |
| `4` | `u32` | Version (`3`) |
| `8` | `u32` | `num_files` |
| `12` | `u32` | `num_parts` |
| `16` | `u32` | `size_records` (`num_parts * 12`) |
| `20` | `u32` | `size_strings` |
| `24` | `u32` | `offset_records` |

- **Part table** (at `offset_records`, 12 bytes/entry): `(part_offset: u32, len_comp: u32, len_decomp: u32)`.
- **String table** (at `offset_records + size_records`): concatenated filenames.
- **File TOC** (at `offset_records + size_records + size_strings`, 44 bytes/entry):
  - `+0`: `entry_type` (`1` = stored raw when `len_comp == len_decomp`, `3` = chunked LZ4 parts)
  - `+4`: `entry_offset`, `+8`: `len_comp`, `+12`: `len_decomp`
  - `+28`: `part_count`, `+32`: `part_index`
  - `+36`: `len_str`, `+40`: `off_str`
- **Localization `.txt` files** in `Text_EN.arc`: `key=value` lines containing Grim Dawn inline color codes (`{^X}` / `^X`) and line breaks (`{^n}`).

---

## 4. Textures (`.tex`)

Grim Dawn `.tex` files wrap a standard DirectDraw Surface (DDS) payload behind a 12-byte header:

```text
0..4   : magic ("TEX\x01" or "TEX\x02")
4..8   : flags / version
8..12  : dds_size (u32 LE)
12..   : DDS file (128-byte DDS_HEADER + pixel data)
```

Inside the 128-byte DDS header (offsets relative to byte `12`):
- `+12`: `height: u32`, `+16`: `width: u32`
- `+80`: `pf_flags: u32` (`& 0x4` → FourCC compressed)
- `+84..88`: `fourcc` (`DXT1`, `DXT3`, `DXT5` supported in software decoder)
- `+88`: `rgb_bit_count` (`24` or `32` uncompressed BGRA/RGBA supported)

### UI & Inventory Sizing Conventions
- **Inventory grid cells:** Each grid square is **32 × 32 px** (`cell_w = ceil(px_w / 32)`, `cell_h = ceil(px_h / 32)` clamped to `1..4`). Reading only bytes `24..32` of `.tex` yields exact `(width, height)` without full DXT decoding.
- **Mastery portraits:**
  - Circular badges crop the upper-left bust (`x=0, y=35, 265×265` → `72×72`) from `skills/skillallocation/skills_classimage01.tex`–`10.tex` (`640×605`).
  - Hover preview popovers resize `skills/classselection/skills_classselectedimage01.tex`–`10.tex` (`644×460` → `280×200`).
- **Disk caching:** Derived databases and maps cache under `<app_data>/cache/` keyed by schema version + SHA-256 fingerprint of `(file_size, mtime)` across installed `.arz`/`.arc` files.
