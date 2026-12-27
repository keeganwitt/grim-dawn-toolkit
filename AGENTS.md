# AGENTS.md — Grim Dawn Toolkit

Engineering guide for AI agents and contributors working on **Grim Dawn Toolkit**, a local-first Windows desktop application (Rust + Tauri v2 + React/TypeScript) for Grim Dawn character respec, inventory/stash management, databases, world map, shrine checklist, build calculation, and 3D character rendering.

---

## 1. Repository Layout

```text
grim-dawn-toolkit/
├── Cargo.toml                         # Rust workspace (gd-core + ui/src-tauri)
├── crates/gd-core/                    # Pure Rust library (no UI dependencies)
│   ├── src/
│   │   ├── cipher.rs                  # Rolling XOR stream reader/writer
│   │   ├── save/                      # Binary parsers & writers
│   │   │   ├── mod.rs                 # CharacterSave (player.gdc)
│   │   │   ├── header.rs              # CharHeader, CharInfo, CharBio, Uid
│   │   │   ├── items.rs               # ItemBase, CharInventory, CharStash
│   │   │   ├── skills.rs              # SkillList, CharSkill, ItemSkill, SubSkill
│   │   │   ├── world.rs               # Respawns, Teleports, Markers, Shrines, Notes, Factions, Tutorials, Crucible
│   │   │   ├── ui_stats.rs            # UiSettings, CharStats
│   │   │   └── stash.rs               # SharedStash (transfer.gst / transfer.gsh)
│   │   ├── archive.rs                 # .arz / .arc / .tex decoders & thumbnail helpers
│   │   ├── gamedata.rs                # Masteries, skill trees, devotions, icons, portraits (cached)
│   │   ├── reference.rs               # Items, affixes, Campaign & SR Monsters, Pets, Shrines (cached)
│   │   ├── shrine_uids.rs             # Verified 16-byte Act 1–7 shrine UIDs
│   │   ├── worldmap.rs                # Stitched Cairn map tiles, riftgates, shrines, labels (cached)
│   │   ├── mesh.rs                    # .msh v3 parser & 3D character/gear scene builder
│   │   ├── respec.rs                  # RespecDraft, validation, mastery switching, hotbar cleanup
│   │   ├── inventory.rs               # Bag/stash views, collision auto-placement, crafting, transfers
│   │   ├── calc.rs                    # Build calculator & equipped-gear overview
│   │   ├── discovery.rs               # Steam/GOG install detection & save root scanning
│   │   ├── backup.rs                  # SHA-256 verification, dated backups, atomic writes, running-game lock
│   │   └── error.rs                   # Typed GdError enum
│   └── tests/
│       ├── core_suite.rs              # Respec, backup, shared stash, inventory, and real-DB tests
│       └── mesh_probe.rs              # 3D character mesh & texture assembly integration test
├── ui/                                # Tauri v2 + React + TypeScript desktop app
│   ├── src/                           # React components, API bindings, types, styles
│   └── src-tauri/                     # Tauri commands (async + spawn_blocking) & config
└── docs/file-formats/                 # Binary & archive format specifications
```

---

## 2. File Format Specifications (Required Reading Before Editing Parsers)

Always read the relevant specification before modifying any binary parser, serializer, archive reader, or asset loader:

1. [Rolling XOR Stream Cipher (`01-rolling-xor-cipher.md`)](./docs/file-formats/01-rolling-xor-cipher.md) — Key header, 256-entry lookup table, `update_key` rules, `seed = 0` mode, block framing.
2. [Character Save Format — `player.gdc` (`02-character-save-gdc.md`)](./docs/file-formats/02-character-save-gdc.md) — All 15 blocks across Vanilla (`v6`), AoM (`v7`), FG (`v8`), and FoA (`inv=11 / stash=11 / skills=7-8 / stats=12`), mixed-version handling, `ItemBase`, interleaved `ShrineList`.
3. [Shared Transfer Stash — `transfer.gst` / `transfer.gsh` (`03-shared-stash-gst-gsh.md`)](./docs/file-formats/03-shared-stash-gst-gsh.md) — Outer block `18`, un-updated zero sentinel, per-sack block `0` wrapping, Softcore/Hardcore transfers.
4. [Game Data Archives & Textures — `.arz`, `.arc`, `.tex` (`04-game-archives-arz-arc-tex.md`)](./docs/file-formats/04-game-archives-arz-arc-tex.md) — Expansion layering (`database`, `gdx1`, `gdx2`, `gdx3`), LZ4 records, DDS/DXT decoding, inventory 32×32 cell sizing, world map stitching, mastery portraits.
5. [Character & Equipment 3D Meshes — `.msh` (`05-character-meshes-msh.md`)](./docs/file-formats/05-character-meshes-msh.md) — TLV chunks `3`–`7`, vertex strides, bone world matrices, `AttachPoint` weapon mounts, worn vs. ground-drop slots.

---

## 3. Core Architectural & Safety Rules

- **Local game data only:** Never scrape GrimTools or external sites. All items, monsters, Shattered Realm variants, pets, shrines, icons, maps, and 3D models must come directly from the user's local Grim Dawn installation.
- **Keep Shattered Realm separate:** Campaign monsters (`records/creatures/enemies/`) and Shattered Realm monsters (`records/endlessdungeon/creatures/enemies/`) have different scaling and must remain separate views.
- **Support arbitrary expansion subsets:** Never assume all expansions are installed, and never assume all blocks in a `player.gdc` share one expansion version—gate every block on its own internal version field.
- **Never mutate real player saves in tests:** Automated tests must only write to `tempfile::tempdir()` or ignored local fixture copies. Real Steam Cloud / Documents saves may only be opened read-only for round-trip verification.
- **Mandatory write-safety invariants (`BackupManager`):**
  1. Block all writes when `Grim Dawn.exe` is running (`GdError::GameIsRunning`).
  2. Verify source SHA-256 has not changed outside the app (`GdError::SourceModifiedExternally`).
  3. Write a dated backup before mutating any `.gdc`, `.gst`, or `.gsh` file.
  4. Re-parse serialized bytes before committing via `atomic_write`.
  5. For cross-file item transfers, commit destination first before removing from source.
- **Keep the Tauri UI responsive:** Heavy archive/mesh/save I/O commands in `ui/src-tauri/src/main.rs` must be `async fn` running inside `tauri::async_runtime::spawn_blocking`, emitting `loading-progress` events for long startup/indexing work.
- **Cache versioning:** Whenever a cached schema changes (`GameDatabase`, `ReferenceDatabase`, `WorldMapPayload`), bump its cache version constant (`GAME_DB_CACHE_VERSION`, `CACHE_SCHEMA_VERSION`, `WORLDMAP_CACHE_VERSION`) so stale caches refresh automatically.

---

## 4. Build, Test & Verification Commands (Windows PowerShell)

```powershell
# Frontend type-check & production bundle
Set-Location ui; pnpm build; Set-Location ..

# Rust workspace compile check (gd-core + Tauri backend)
cargo check --workspace

# Core test suite (respec, backup, shared stash, inventory, real-DB validation)
cargo test -p gd-core --test core_suite -- --nocapture

# 3D character mesh & texture assembly test
cargo test -p gd-core --test mesh_probe -- --nocapture

# Run desktop app in dev mode
Set-Location ui; pnpm tauri dev
```

Note: Root `Cargo.toml` enables `opt-level = 3` for compression/image crates (`lz4_flex`, `flate2`, `miniz_oxide`, `png`) under `[profile.dev.package.*]` so archive and texture decoding remain fast during development.

---

## 5. Code Style

- **Comments:** Default to none; prefer clear names. Add a short comment (max 2 lines) only for external constraints (binary quirks, platform behavior), decisions that look like bugs, or failed alternatives.
- **Git worktrees:** Place worktrees inside `.worktrees/` within the repository root.
