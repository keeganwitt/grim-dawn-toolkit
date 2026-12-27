# Character Save File Specification (`player.gdc`)

Reference implementations:
- [`crates/gd-core/src/save/mod.rs`](../../crates/gd-core/src/save/mod.rs)
- [`crates/gd-core/src/save/header.rs`](../../crates/gd-core/src/save/header.rs)
- [`crates/gd-core/src/save/items.rs`](../../crates/gd-core/src/save/items.rs)
- [`crates/gd-core/src/save/skills.rs`](../../crates/gd-core/src/save/skills.rs)
- [`crates/gd-core/src/save/world.rs`](../../crates/gd-core/src/save/world.rs)
- [`crates/gd-core/src/save/ui_stats.rs`](../../crates/gd-core/src/save/ui_stats.rs)

Each character resides in `<save_root>/_<CharacterName>/player.gdc` (leading underscore required by Grim Dawn). All fields are encoded using the [Rolling XOR Stream Format](./01-rolling-xor-cipher.md).

---

## 1. Top-Level Layout

| Order | Section | Block ID | Supported Versions | Notes |
| --- | --- | --- | --- | --- |
| 0 | Key header | — | — | `seed = raw_u32 ^ 0x5555_5555` |
| 1 | Magic | — | — | `u32(true)` == `0x5843_4447` (`"GDCX"` LE) |
| 2 | `CharHeader` | — | `1 \| 2` | Followed by `u32(false) == 0` terminator |
| 3 | File version | — | `6 \| 7 \| 8` | `6` = Vanilla, `7` = AoM, `8` = FG / FoA |
| 4 | Character `Uid` | — | — | 16 raw bytes (`read_u8` × 16) |
| 5 | `CharInfo` | `1` | `3 \| 4 \| 5` | Difficulty, money, tributes, texture, loot filters |
| 6 | `CharBio` | `2` | `8` | Level, XP, unspent points, attributes, health/energy |
| 7 | `CharInventory` | `3` | `4 \| 8 \| 11` | Bags (`sacks`) + 16 equipped slots |
| 8 | `CharStash` | `4` | `5 \| 6 \| 8 \| 10 \| 11` | Personal character stash tabs |
| 9 | `RespawnList` | `5` | `1` | 3 difficulty UID lists + 3 active spawn UIDs |
| 10 | `TeleportList` | `6` | `1` | 3 difficulty riftgate UID lists |
| 11 | `MarkerList` | `7` | `1` | 3 difficulty map marker UID lists |
| 12 | `ShrineList` | `17` | `2` | **6 interleaved** `(restored, discovered)` UID lists |
| 13 | `SkillList` | `8` | `5 \| 6 \| 7 \| 8` | Mastery, class, devotion, item, and sub-skills |
| 14 | `NoteList` | `12` | `1` | Collected lore note `.dbr` paths |
| 15 | `FactionList` | `13` | `5` | Active faction + per-faction standing/boosts |
| 16 | `UiSettings` | `14` | `4 \| 5 \| 6 \| 7` | Weapon skills, hotbar skill sets, camera distance |
| 17 | `TutorialList` | `15` | `1` | Seen tutorial page IDs |
| 18 | `CharStats` | `16` | `7 \| 9 \| 11 \| 12` | Play time, kills, difficulty stats, SR/FoA stats |
| 19 | `CrucibleTokens` | `10` | `2` | Present only when top-level `version >= 7` |

**Important expansion quirk:** Characters migrated across expansions often contain **mixed block versions** (for example, `version = 8`, `inventory = 11`, `skills = 5`, `ui = 5`). Parsers must gate every block on **its own internal block version**, never solely on the top-level file version or `expansion_status`.

---

## 2. Key Block Details

### `CharHeader` (unframed, terminated by `u32(false) == 0`)
- `version: u32` (`1` = Vanilla, `2` = AoM+)
- `name: wide_string` (UTF-16LE display name; must stay synchronized with `_<Name>` folder on rename)
- `sex: u8` (`0` = Female, `1` = Male)
- `class_id: string` (e.g., `"tagSkillClassName0104"` for Blademaster; `""` if classless)
- `level: u32`
- `hardcore: u8` (`0` = Softcore, `1` = Hardcore)
- `expansion_status: u8` *(if `version >= 2`)* — bitmask:
  - `0` = Vanilla
  - `1` (`0b001`) = Ashes of Malmouth
  - `3` (`0b011`) = Forgotten Gods
  - `7` (`0b111`) = Fangs of Asterkarn

### `CharBio` (Block `2`, version `8`)
- `level, experience, modifier_points, skill_points, devotion_points, total_devotion : u32`
- `physique, cunning, spirit, health, energy : f32`
- Attribute clicks map to `base + points * 8` (where `base = 50` and increment `= 8` from `playerlevels.dbr`).

### `ItemBase` (shared by `CharInventory`, `CharStash`, and `SharedStash`)
Version-gated by the enclosing container version (`inventory.version`, `stash.version`, or `shared_stash.version`):

```text
item_id            : string
prefix_id          : string
suffix_id          : string
modifier_id        : string
transmute_id       : string       // Illusion override .dbr (used for 3D rendering when non-empty)
seed               : u32
relic_id           : string       // Attached component .dbr
relic_bonus_id     : string
relic_seed         : u32
enchantment_id     : string       // Attached augment .dbr
enchantment_level  : u32
enchantment_seed   : u32
if container_version >= 8:
    ascendant_id    : string      // FoA / v8+ ascendant modifier
    ascendant_2h_id : string
var1               : u32          // Component completion / shard count
stack_count        : u32
if container_version >= 8:
    rerolls_used       : u32
if container_version >= 11:
    affix_rerolls_used : u32
```

### `CharInventory` (Block `3`, versions `4 | 8 | 11`)
- `flag: u8` — if `0`, no sacks or equipment follow.
- If `flag != 0`:
  - `num_sacks: u32`, `focused: u32`, `selected: u32`
  - `num_sacks` × `InventorySack` (each wrapped in sub-block `0`): `temp_bool: u8`, `count: u32`, then `count` × `(ItemBase, x: i32, y: i32)`.
    - Default grid sizes: Sack `0` (Main Backpack) = **12 × 8**; Extra Bags (`1..`) = **8 × 8**.
  - `EquippedContainer`:
    - `use_alternate: u8` (`0` = Weapon Set I active, `1` = Weapon Set II active)
    - `equipment`: **12** × `(ItemBase, attached: u8)` in fixed slot order:
      `[0] Head, [1] Amulet, [2] Chest, [3] Legs, [4] Feet, [5] Hands, [6] Ring Right, [7] Ring Left, [8] Waist, [9] Shoulders, [10] Medal, [11] Relic`
    - `alternate1: u8`, `weapon1`: **2** × `(ItemBase, attached: u8)` (`Main Hand`, `Off Hand`)
    - `alternate2: u8`, `weapon2`: **2** × `(ItemBase, attached: u8)` (`Main Hand`, `Off Hand`)

### `CharStash` (Block `4`, versions `5 | 6 | 8 | 10 | 11`)
- If `version >= 6`: `num_pages: u32`, then `num_pages` × `StashPage` (each wrapped in sub-block `0`).
- If `version == 5`: implicitly **1** `StashPage` with **no** sub-block `0` wrapper.
- Each `StashPage`: `width: u32`, `height: u32`, `count: u32`, `count` × `(ItemBase, x: f32, y: f32)`.
- If `version >= 10`: `border_index, border_color_index, symbol_index, symbol_color_index : u32`, `button_name: wide_string`.

### `ShrineList` (Block `17`, version `2`)
Contains 6 `Vec<Uid>` arrays (16-byte shrine UIDs matched against `crates/gd-core/src/shrine_uids.rs`), stored as **interleaved `(restored, discovered)` pairs** per difficulty:
- `[0]` Normal Restored, `[1]` Normal Discovered
- `[2]` Elite Restored, `[3]` Elite Discovered
- `[4]` Ultimate Restored, `[5]` Ultimate Discovered

### `SkillList` (Block `8`, versions `5 | 6 | 7 | 8`)
- `CharSkill` layout changes between `version <= 6` and `version >= 7`:
  - `<= 6`: `name, level, enabled, devotion_level, experience, active_int (u32), locked (u8), transition (u8), auto_cast_skill, auto_cast_controller`
  - `>= 7`: `name, level, enabled, locked (u8), devotion_level, experience, sub_level (u32), active_byte (u8), transition (u8), auto_cast_skill, auto_cast_controller`
- **Devotion XP preservation:** Unallocating a devotion celestial power sets `level = 0` while keeping the `CharSkill` entry (with `devotion_level` and `experience`) so the player does not lose devotion XP if they re-spec into it later.
- `sub_skills` list exists only when `version >= 6`.

### `UiSettings` (Block `14`, versions `4 | 5 | 6 | 7`)
- Contains 5 `UiWeaponSkill` entries followed by hotbar `UiSlot` arrays (`slot_type == 0` Skill, `slot_type == 4` Item, other values empty/action slots).
- Fixed slot counts before v7: `v4 = 36`, `v5 = 46`, `v6 = 47`; `v7+` explicitly prefixes `num_sets: u32`, `slots_per_set: u32`, and per-set `skill_set_id: u32`.

---

## 3. Safe Editing & Persistence Invariants

All save mutations in `gd-core` (`BackupManager`) enforce:
1. **Running-game lock:** Abort with `GdError::GameIsRunning` if `Grim Dawn.exe` is running.
2. **External-edit detection:** Re-hash `player.gdc` (SHA-256) and reject (`GdError::SourceModifiedExternally`) if changed since load.
3. **Pre-write dated backup:** Persist raw original bytes + JSON metadata under `<app_data>/backups/` before any mutation.
4. **Parse-before-commit:** Re-parse encoded bytes with `CharacterSave::from_bytes` before atomic temp-file write + rename.
5. **Safe rename:** Update `header.name` and rename `_<OldName>` → `_<NewName>` only if the target folder does not already exist.
