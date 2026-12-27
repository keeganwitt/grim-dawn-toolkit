# Character & Equipment 3D Mesh Specification (`.msh`)

Reference implementation: [`crates/gd-core/src/mesh.rs`](../../crates/gd-core/src/mesh.rs)

Grim Dawn character bodies, worn armor, and weapons are stored as `.msh` v3 binary files inside `Creatures.arc` and `Items.arc` across Base + `gdx1`–`gdx3`.

---

## 1. File Framing (TLV Chunks)

```text
0..4 : magic == b"MSH\x03" (prefix b"MSH")
4..  : repeated TLV chunks until EOF:
         chunk_id  : u32 LE
         chunk_len : u32 LE
         payload   : [u8; chunk_len]
```

| Chunk ID | Contents |
| --- | --- |
| `3` | ASCII `AttachPoint` definitions (weapon/effect mount transforms on bones) |
| `4` | Interleaved vertex buffer & attribute declarations |
| `5` | 16-bit triangle index buffer & submesh table |
| `6` | Hierarchical skeleton bones (88 bytes each) |
| `7` | Material shaders & typed shader parameters (texture paths) |

---

## 2. Chunk Specifications

### Chunk `4` — Vertices
```text
num_attrs    : u32
stride       : u32
vertex_count : u32
attr_ids     : [u32; num_attrs]
vertex_data  : [u8; vertex_count * stride]
```

Attribute ID sizes:
| `attr_id` | Meaning | Byte Size |
| --- | --- | --- |
| `0` | Position (`f32 × 3`) | 12 |
| `1` | Normal (`f32 × 3`) | 12 |
| `2`, `3` | Tangent / Bitangent (`f32 × 3`) | 12 |
| `4` | UV (`f32 × 2`; DirectX top-down V, matches Three.js with `flipY = false`) | 8 |
| `5` | Bone weights (`f32 × 4`) | 16 |
| `6` | Bone indices (`u8 × 4`) | 4 |
| `7` | Vertex color (`u8 × 4`) | 4 |

### Chunk `5` — Indices & Submeshes
```text
num_triangles : u32
num_submeshes : u32
indices       : [u16; num_triangles * 3]
submeshes     : num_submeshes × {
    material_index : u32,
    first_triangle : u32,
    num_triangles  : u32,
    bounds_and_pad : [u8; 28],
    num_bone_refs  : u32,
    bone_refs      : [u32; num_bone_refs],
}
```

### Chunk `6` — Skeleton Bones
```text
bone_count : u32
bones      : bone_count × {
    name         : [u8; 32]   // NUL-terminated ASCII
    first_child  : u32
    num_children : u32
    matrix_3x4   : [f32; 12]  // 3 basis axes (x, y, z) + origin (o) -> column-major mat4
}
```

World bone transforms are computed via depth-first traversal from bone `0`: `world[child] = world[parent] * local[child]`.

### Chunk `7` — Materials & Texture Parameters
```text
num_materials : u32
materials     : num_materials × {
    shader_len : u32, shader : [u8; shader_len]
    num_params : u32
    params     : num_params × {
        name_len : u32, name : [u8; name_len]
        ptype    : u32
        value    : depends on ptype
    }
}
```

Parameter type payload sizes:
- `7` or `12`: length-prefixed string (`len: u32`, `bytes[len]`). Keys `baseTexture`, `bumpTexture`, `glowTexture` provide fallback `.tex` paths when the item `.dbr` omits explicit texture overrides.
- `1`, `2`, `10`: 4 bytes (`u32` / `f32`)
- `11`: 8 bytes (`vec2`)
- `9`: 12 bytes (`vec3`)
- `8`: 16 bytes (`vec4`)

### Chunk `3` — Attach Points (ASCII)
Contains `AttachPoint` blocks specifying `name`, `boneName` (e.g., `Bip01 R Weapon`, `Bip01 L Weapon`), and local basis vectors (`xAxis`, `yAxis`, `zAxis`, `origin`). World attach transform is `bone_world[boneName] * local_attach`. Weapons attach to `"R Hand"` (Main Hand) and `"L Hand"` (Off Hand) from the hero skeleton.

---

## 3. Character Assembly Rules

1. **Base hero record:** `records/creatures/pc/malepc01.dbr` (`sex != 0`) or `femalepc01.dbr` (`sex == 0`).
2. **Worn vs. ground-drop slots:** Only worn armor slots (`Head [0]`, `Chest [2]`, `Legs [3]`, `Feet [4]`, `Hands [5]`, `Shoulders [9]`) and the active weapon set (`Main Hand`, `Off Hand`) are added to the 3D scene. Jewelry, Waist, Medal, and Relic `.msh` files are ground-drop loot props and are excluded.
3. **Illusion & default fallback:** If an equipped item sets `transmute_id`, that `.dbr` is resolved for visuals instead of `item_id`. Unoccupied body slots (`Head`, `Chest`, `Legs`, `Hands`, `Feet`) fall back to `default*Piece` fields on the player PC `.dbr`.
4. **Gender-aware fields:** Mesh resolution prioritizes `armorMaleMesh` / `maleMesh` / `mesh` (or female equivalents), and textures prioritize `baseTexture` / `femaleBaseTexture` and `glowTexture`, falling back to Chunk `7` material textures.
