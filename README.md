# Grim Dawn Toolkit

An independent, open-source Windows desktop toolkit for **Grim Dawn** built with **Rust**, **Tauri v2**, and **React + TypeScript**.

All game data (masteries, skill trees, devotion constellations, items, campaign monsters, Shattered Realm variants, pets, shrines, world map tiles, 3D character/equipment meshes, and soundtrack audio) is read directly from your local Grim Dawn installation's `.arz` and `.arc` archives—no copyrighted assets are bundled and no external scraping is required.

## Screenshots

### Skill tree

Inspect Cadence and its rank in the Soldier mastery tree.

![Soldier mastery tree with Cadence pinned in the skill inspector](./docs/screenshots/skill-tree.webp)

### Devotions

Filter to invested constellations and review unlocked stars and affinity totals.

![Devotion panel showing affinity totals and invested stars in Assassin’s Blade, Crossroads, and Tortoise](./docs/screenshots/devotions.webp)

### World map

Explore Cairn with riftgate and devotion shrine markers.

![Cairn world map with labeled regions, blue riftgate markers, and gold shrine markers](./docs/screenshots/world-map.webp)

## Implemented Features

- **Character Sheet, Paperdoll & 3D Character Viewer**
  - In-game paperdoll equipment layout with rarity borders, item icons, hover stat inspection, and live Weapon Set I / II toggle
  - Real-time Three.js 3D character render wearing your character's equipped armor, weapons, and illusions (`.msh` v3 + `.tex` textures)
  - Character stats, combat stats, resistances, and safe inline character renaming (`header.name` + `_<Name>` folder)
- **Inventory, Personal Stash & Shared Transfer Stash Management**
  - Visual grid views of character bags (12×8 main + 8×8 extra bags), personal stash, and shared transfer stashes (`transfer.gst` Softcore & `transfer.gsh` Hardcore)
  - Transfer items between any characters (including **Hardcore ↔ Softcore**), personal stashes, and shared stashes with collision-free auto-placement
  - Remove items and craft items from the local database (base item + optional prefix, suffix, component, augment, and stack count)
- **Character Respec & Mastery Switching**
  - Direct interactive skill-tree editing with real in-game skill icons, dependency connectors, mastery portraits, and an **Edit / View Only** toggle
  - Mastery switching with automatic point refunds, `class_id` updates, and hotbar/auto-cast cleanup
  - Earned-budget validation for attributes, skills, and devotions (preserves celestial devotion XP)
  - Supports Vanilla, *Ashes of Malmouth*, *Forgotten Gods*, and *Fangs of Asterkarn* `player.gdc` block versions
- **Safety & Automatic Backups**
  - Detects Steam Cloud saves, Steam local / GOG Documents saves, and custom save folders
  - Blocks all writes when `Grim Dawn.exe` is running
  - SHA-256 verification before writes prevents overwriting saves modified outside the app
  - Automatic dated backup history per character with atomic writes and pre-restore backups
- **Local Reference Databases (cached on disk)**
  - **Item Database** (equipment, components, augments, relics, blueprints, sets)
  - **Campaign Monster Database** and separate **Shattered Realm Monster Database** with shard scaling
  - **Pet Database** (player-summoned pets and pet vs. player bonus scaling)
- **Devotion Shrine Checklist & Stitched World Map**
  - Normal / Elite / Ultimate shrine checklist synced live with `player.gdc`
  - Scrollable, zoomable, stitched Cairn World Map with Riftgate pins, Devotion Shrine pins, region labels, and search
- **Build Calculator**
  - Syncs from a loaded character or runs offline with attributes, mastery bars, gear stats, effective skill ranks, and Normal/Elite/Ultimate resistance penalties and overcaps
- **Built-In Soundtrack Player**
  - Persistent bottom media player streaming `.ogg` music tracks directly from local `Sound.arc` archives across all installed expansions, with play/pause, scrubbing, shuffle, repeat, volume, and `.ogg` export

## Documentation

- Contributor & agent guide: [`AGENTS.md`](./AGENTS.md)
- Binary & archive format specifications: [`docs/file-formats/`](./docs/file-formats/)

## Steam and Proton paths

On Linux, the toolkit can look up Steam game libraries, including native and Flatpak Steam installations, and locate saves in the game's Proton prefix. Linux installer builds and the Proton running-game write guard are tracked separately.

## Building a Release

On `main`, commit the version in `ui/src-tauri/tauri.conf.json` and push it to `origin/main`. From PowerShell, preview the tag, then run the script when ready.

```powershell
.\scripts\release.ps1 -WhatIf
.\scripts\release.ps1
```

Pushing the version tag starts the **Release build** workflow. Download the Windows MSI and NSIS installers from that run's **Artifacts** section.

## Running Locally

```powershell
# Run Rust core tests
cargo test -p gd-core

# Launch the Tauri desktop app in development mode
Set-Location ui
pnpm install
pnpm tauri dev
```
