use std::path::{Path, PathBuf};

#[cfg(all(test, target_os = "linux"))]
#[path = "discovery_linux_tests.rs"]
mod linux_tests;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::Result;
use crate::save::CharacterSave;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveSourceKind {
    SteamCloud,
    LocalDocuments,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveRootCandidate {
    pub kind: SaveSourceKind,
    pub label: String,
    pub path: PathBuf,
    pub character_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterSummary {
    pub id: String,
    pub folder_name: String,
    pub save_path: PathBuf,
    pub source_kind: SaveSourceKind,
    pub name: String,
    pub level: u32,
    pub class_id: String,
    pub hardcore: bool,
    pub expansion_status: u8,
    #[serde(default)]
    pub file_version: u32,
    #[serde(default)]
    pub save_format_label: String,
    #[serde(default)]
    pub block_versions: String,
    pub sha256: String,
    #[serde(default)]
    pub parse_error: Option<String>,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[cfg(target_os = "linux")]
pub fn detect_game_install_dirs() -> Vec<PathBuf> {
    linux_install_dirs(&crate::steam_linux::SteamPaths::discover())
}

#[cfg(target_os = "linux")]
fn linux_install_dirs(steam: &crate::steam_linux::SteamPaths) -> Vec<PathBuf> {
    steam
        .install_dirs("219990", "Grim Dawn")
        .into_iter()
        .filter(|path| path.join("database/database.arz").is_file())
        .collect()
}

#[cfg(not(target_os = "linux"))]
pub fn detect_game_install_dirs() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let static_paths = [
        r"C:\Program Files (x86)\Steam\steamapps\common\Grim Dawn",
        r"C:\Program Files\Steam\steamapps\common\Grim Dawn",
        r"C:\Program Files (x86)\GOG Galaxy\Games\Grim Dawn",
        r"C:\GOG Games\Grim Dawn",
        r"D:\SteamLibrary\steamapps\common\Grim Dawn",
        r"D:\Games\Grim Dawn",
    ];
    for p in static_paths {
        let path = PathBuf::from(p);
        if path.join("database").join("database.arz").is_file() {
            candidates.push(path);
        }
    }

    if let Some(steam_vdf) = find_steam_library_vdf()
        && let Ok(text) = std::fs::read_to_string(steam_vdf)
    {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("\"path\"") {
                let parts: Vec<&str> = trimmed.split('"').collect();
                if let Some(lib_path) = parts.get(3) {
                    let unescaped = lib_path.replace("\\\\", "\\");
                    let gd = PathBuf::from(unescaped)
                        .join("steamapps")
                        .join("common")
                        .join("Grim Dawn");
                    if gd.join("database").join("database.arz").is_file() && !candidates.contains(&gd)
                    {
                        candidates.push(gd);
                    }
                }
            }
        }
    }

    candidates
}

#[cfg(not(target_os = "linux"))]
fn find_steam_library_vdf() -> Option<PathBuf> {
    for base in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        let p = PathBuf::from(base).join("steamapps").join("libraryfolders.vdf");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

#[cfg(target_os = "linux")]
pub fn discover_save_roots() -> Vec<SaveRootCandidate> {
    linux_save_roots(&crate::steam_linux::SteamPaths::discover())
}

#[cfg(target_os = "linux")]
fn linux_save_roots(steam: &crate::steam_linux::SteamPaths) -> Vec<SaveRootCandidate> {
    let mut roots = Vec::new();
    for path in steam.proton_save_dirs("219990", "Documents/My Games/Grim Dawn/save/main") {
        roots.push(SaveRootCandidate {
            character_count: count_characters_in_root(&path),
            kind: SaveSourceKind::LocalDocuments,
            label: "Proton Documents Saves".into(),
            path,
        });
    }
    for (account, path) in steam.cloud_save_dirs("219990", "save/main") {
        if !roots.iter().any(|root| root.path == path) {
            roots.push(SaveRootCandidate {
                character_count: count_characters_in_root(&path),
                kind: SaveSourceKind::SteamCloud,
                label: format!("Steam Cloud Saves (Account {account})"),
                path,
            });
        }
    }
    roots
}

#[cfg(not(target_os = "linux"))]
pub fn discover_save_roots() -> Vec<SaveRootCandidate> {
    let mut roots = Vec::new();

    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let docs_candidates = [
            PathBuf::from(&user_profile)
                .join("Documents")
                .join("My Games")
                .join("Grim Dawn")
                .join("save")
                .join("main"),
            PathBuf::from(&user_profile)
                .join("OneDrive")
                .join("Documents")
                .join("My Games")
                .join("Grim Dawn")
                .join("save")
                .join("main"),
        ];
        for path in docs_candidates {
            if path.is_dir() {
                let count = count_characters_in_root(&path);
                roots.push(SaveRootCandidate {
                    kind: SaveSourceKind::LocalDocuments,
                    label: "Local / GOG Documents Saves".to_string(),
                    path,
                    character_count: count,
                });
            }
        }
    }

    for steam_base in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        let userdata = PathBuf::from(steam_base).join("userdata");
        let Ok(entries) = std::fs::read_dir(&userdata) else {
            continue;
        };
        for entry in entries.flatten() {
            let main_dir = entry
                .path()
                .join("219990")
                .join("remote")
                .join("save")
                .join("main");
            if main_dir.is_dir() {
                let account_id = entry.file_name().to_string_lossy().into_owned();
                let count = count_characters_in_root(&main_dir);
                roots.push(SaveRootCandidate {
                    kind: SaveSourceKind::SteamCloud,
                    label: format!("Steam Cloud Saves (Account {account_id})"),
                    path: main_dir,
                    character_count: count,
                });
            }
        }
    }

    roots
}

fn count_characters_in_root(root: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(root) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.path().join("player.gdc").is_file())
        .count()
}

pub fn scan_characters(root: impl AsRef<Path>, source_kind: SaveSourceKind) -> Result<Vec<CharacterSummary>> {
    let root = root.as_ref();
    let mut results = Vec::new();

    if root.join("player.gdc").is_file() {
        results.push(inspect_character_or_unreadable(
            &root.join("player.gdc"),
            source_kind,
        ));
        return Ok(results);
    }

    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let candidate = entry.path().join("player.gdc");
        if candidate.is_file() {
            results.push(inspect_character_or_unreadable(
                &candidate,
                source_kind.clone(),
            ));
        }
    }

    results.sort_by(|a, b| {
        a.parse_error
            .is_some()
            .cmp(&b.parse_error.is_some())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(results)
}

fn inspect_character_or_unreadable(path: &Path, source_kind: SaveSourceKind) -> CharacterSummary {
    match inspect_character_file(path, source_kind.clone()) {
        Ok(summary) => summary,
        Err(err) => {
            let folder_name = path
                .parent()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Unknown".to_string());
            let display_name = folder_name.trim_start_matches('_').to_string();
            let sha256 = std::fs::read(path)
                .map(|b| sha256_hex(&b))
                .unwrap_or_default();
            CharacterSummary {
                id: path.to_string_lossy().into_owned(),
                folder_name,
                save_path: path.to_path_buf(),
                source_kind,
                name: if display_name.is_empty() {
                    "Unreadable Character".to_string()
                } else {
                    display_name
                },
                level: 0,
                class_id: String::new(),
                hardcore: false,
                expansion_status: 0,
                file_version: 0,
                save_format_label: String::new(),
                block_versions: String::new(),
                sha256,
                parse_error: Some(err.to_string()),
            }
        }
    }
}

fn format_save_version_label(save: &CharacterSave) -> String {
    let era = if save.header.expansion_status >= 7
        || save.inventory.version >= 11
        || save.stats.version >= 12
    {
        "FoA"
    } else if save.header.expansion_status >= 3 || save.version >= 8 {
        "FG"
    } else if save.header.expansion_status >= 1 || save.version == 7 {
        "AoM"
    } else {
        "Vanilla"
    };
    format!("v{} · {era}", save.version)
}

pub fn inspect_character_file(path: &Path, source_kind: SaveSourceKind) -> Result<CharacterSummary> {
    let bytes = std::fs::read(path)?;
    let sha256 = sha256_hex(&bytes);
    let save = CharacterSave::from_bytes(&bytes)?;
    let folder_name = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| save.header.name.clone());
    let save_format_label = format_save_version_label(&save);
    let block_versions = format!(
        "v{} · inv {} · stash {} · skills {} · ui {} · stats {} · exp {}",
        save.version,
        save.inventory.version,
        save.stash.version,
        save.skills.version,
        save.ui.version,
        save.stats.version,
        save.header.expansion_status
    );
    Ok(CharacterSummary {
        id: path.to_string_lossy().into_owned(),
        folder_name,
        save_path: path.to_path_buf(),
        source_kind,
        name: save.header.name,
        level: save.header.level,
        class_id: save.header.class_id,
        hardcore: save.header.hardcore != 0,
        expansion_status: save.header.expansion_status,
        file_version: save.version,
        save_format_label,
        block_versions,
        sha256,
        parse_error: None,
    })
}
