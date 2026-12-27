# Shared Transfer Stash Specification (`transfer.gst` / `transfer.gsh`)

Reference implementation: [`crates/gd-core/src/save/stash.rs`](../../crates/gd-core/src/save/stash.rs)

Shared transfer stashes live one directory above `main/` (i.e., `<save_root>/..`):

| Filename | Scope |
| --- | --- |
| `transfer.gst` | Active Softcore shared transfer stash |
| `transfer.gsh` | Active Hardcore shared transfer stash |
| `transfer.dst` / `transfer.dsh` | Legacy pre-migration Forgotten Gods / AoM backup stashes |
| `transfer.cst` | Legacy Crucible / Vanilla stash |

All files use the [Rolling XOR Stream Format](./01-rolling-xor-cipher.md).

---

## 1. Binary Layout

```text
key_header       : u32 raw  -> seed = raw ^ 0x5555_5555
header_magic     : u32(true)   == 2
outer_block      : block_start(id = 18)
  version        : u32(true)   in {4, 5, 8, 10, 11}
  sentinel       : u32(false)  == 0            // MUST use update_key = false
  mod_name       : string
  if version >= 5:
      expansion_status : u8                    // 0 = Base, 1 = AoM, 3 = FG, 7 = FoA
  num_sacks      : u32(true)
  sacks          : num_sacks × SharedSack
outer_block_end  : block_end   (u32(false) == 0)
```

### `SharedSack` Layout

```text
sack_block       : block_start(id = 0)         // ALWAYS wrapped, even when version == 5
  width          : u32(true)                   // typically 10
  height         : u32(true)                   // typically 18
  item_count     : u32(true)
  items          : item_count × (ItemBase(version), x: f32(true), y: f32(true))
  if version >= 10:
      border_index       : u32(true)
      border_color_index : u32(true)
      symbol_index       : u32(true)
      symbol_color_index : u32(true)
      button_name        : wide_string
sack_block_end   : block_end   (u32(false) == 0)
```

---

## 2. Subtle Differences vs. `CharStash` in `player.gdc`

1. **Un-updated zero sentinel:** Immediately after `version`, shared stash files contain a `u32` zero written with `update_key = false`. Failing to set `update_key = false` corrupts the cipher state for `mod_name` and all subsequent fields.
2. **Sub-block `0` on `version == 5`:** Unlike `CharStash` inside `player.gdc` (where `v5` omits the sub-block `0` wrapper), every `SharedSack` in `transfer.gst` / `transfer.dst` is wrapped in block `0` regardless of version.
3. **Float grid coordinates:** Both personal and shared stashes store item grid positions `(x, y)` as `f32` cell coordinates (`0.0..width`, `0.0..height`), whereas `InventorySack` stores `(x, y)` as `i32`.

---

## 3. Cross-Mode & Cross-Version Transfers

[`crates/gd-core/src/inventory.rs`](../../crates/gd-core/src/inventory.rs) models bags, personal stashes, and shared stashes uniformly via `ContainerRef`:
- When transferring between files of different `ItemBase` versions (e.g. `v4` ↔ `v11`), `ItemBase::write` conditionally serializes or omits v8/v11 fields according to the destination container's version.
- When transferring into a non-existent `transfer.gsh` / `transfer.gst`, `gd-core` infers `(version, expansion_status)` from the sibling stash file (defaulting to `(11, 7)` for FoA) and creates a 1-tab `10 × 18` stash.
- Multi-file transfers write and verify the **destination** file first (with backup) before removing from the **source** file (with backup) so a full destination or external modification never loses an item.
