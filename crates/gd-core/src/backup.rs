use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::discovery::sha256_hex;
use crate::error::{GdError, Result};
use crate::save::{CharacterSave, SharedStash};

pub const DEFAULT_BACKUP_RETENTION: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupEntry {
    pub id: String,
    pub character_name: String,
    pub created_at: String,
    pub reason: String,
    pub original_sha256: String,
    pub size_bytes: usize,
    pub backup_file: PathBuf,
}

#[derive(Debug, Clone)]
pub struct BackupManager {
    backup_root: PathBuf,
    retention_limit: usize,
    block_when_game_running: bool,
}

impl BackupManager {
    pub fn new(backup_root: impl Into<PathBuf>, retention_limit: usize) -> Self {
        Self {
            backup_root: backup_root.into(),
            retention_limit: retention_limit.max(1),
            block_when_game_running: true,
        }
    }

    pub fn with_game_running_check(mut self, enabled: bool) -> Self {
        self.block_when_game_running = enabled;
        self
    }

    pub fn ensure_game_not_running(&self) -> Result<()> {
        if self.block_when_game_running && is_grim_dawn_running() {
            return Err(GdError::GameIsRunning);
        }
        Ok(())
    }

    fn check_game_not_running(&self) -> Result<()> {
        self.ensure_game_not_running()
    }

    fn character_dir(&self, save_path: &Path) -> PathBuf {
        let key = sha256_hex(save_path.to_string_lossy().to_lowercase().as_bytes());
        let folder_hint = save_path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| sanitize_component(&n.to_string_lossy()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "character".to_string());
        self.backup_root
            .join(format!("{folder_hint}_{}", &key[..12]))
    }

    pub fn create_backup(
        &self,
        save_path: &Path,
        character_name: &str,
        reason: &str,
    ) -> Result<BackupEntry> {
        let raw = fs::read(save_path)
            .map_err(|e| GdError::BackupFailed(format!("failed reading source save: {e}")))?;
        let original_sha256 = sha256_hex(&raw);

        let dir = self.character_dir(save_path);
        fs::create_dir_all(&dir)
            .map_err(|e| GdError::BackupFailed(format!("failed creating backup dir: {e}")))?;

        let now = OffsetDateTime::now_utc();
        let created_at = now
            .format(&Rfc3339)
            .unwrap_or_else(|_| now.unix_timestamp().to_string());
        let nanos = now.unix_timestamp_nanos();
        let id = format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z_{}",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute(),
            now.second(),
            (nanos % 1_000_000_000).abs()
        );

        let backup_file = dir.join(format!("{id}.gdc"));
        let meta_file = dir.join(format!("{id}.json"));

        let entry = BackupEntry {
            id,
            character_name: character_name.to_string(),
            created_at,
            reason: reason.to_string(),
            original_sha256,
            size_bytes: raw.len(),
            backup_file: backup_file.clone(),
        };

        atomic_write(&backup_file, &raw)
            .map_err(|e| GdError::BackupFailed(format!("failed writing backup file: {e}")))?;

        let meta_json = serde_json::to_vec_pretty(&entry)
            .map_err(|e| GdError::BackupFailed(format!("failed serializing backup metadata: {e}")))?;
        atomic_write(&meta_file, &meta_json)
            .map_err(|e| GdError::BackupFailed(format!("failed writing backup metadata: {e}")))?;

        self.prune_old_backups(&dir)?;
        Ok(entry)
    }

    pub fn list_backups(&self, save_path: &Path) -> Result<Vec<BackupEntry>> {
        let dir = self.character_dir(save_path);
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut entries = Vec::new();
        for item in fs::read_dir(&dir)? {
            let item = item?;
            let path = item.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(bytes) = fs::read(&path)
                && let Ok(meta) = serde_json::from_slice::<BackupEntry>(&bytes)
                && meta.backup_file.is_file()
            {
                entries.push(meta);
            }
        }
        entries.sort_by(|a, b| b.id.cmp(&a.id));
        Ok(entries)
    }

    pub fn apply_save_with_backup(
        &self,
        save_path: &Path,
        expected_source_sha256: &str,
        updated: &CharacterSave,
        reason: &str,
    ) -> Result<(BackupEntry, String)> {
        self.check_game_not_running()?;
        verify_source_unchanged(save_path, expected_source_sha256)?;
        let backup = self.create_backup(save_path, &updated.header.name, reason)?;
        let encoded = updated.to_bytes();
        let _ = CharacterSave::from_bytes(&encoded)?;
        atomic_write(save_path, &encoded)?;
        Ok((backup, sha256_hex(&encoded)))
    }

    pub fn apply_shared_stash_with_backup(
        &self,
        stash_path: &Path,
        expected_source_sha256: Option<&str>,
        updated: &SharedStash,
        label: &str,
        reason: &str,
    ) -> Result<(Option<BackupEntry>, String)> {
        self.check_game_not_running()?;
        let backup = if stash_path.is_file() {
            if let Some(expected) = expected_source_sha256 {
                verify_source_unchanged(stash_path, expected)?;
            }
            Some(self.create_backup(stash_path, label, reason)?)
        } else {
            None
        };
        let encoded = updated.to_bytes();
        let _ = SharedStash::from_bytes(&encoded)?;
        atomic_write(stash_path, &encoded)?;
        Ok((backup, sha256_hex(&encoded)))
    }

    pub fn restore_backup(
        &self,
        save_path: &Path,
        expected_current_sha256: &str,
        backup_id: &str,
    ) -> Result<(BackupEntry, String)> {
        self.check_game_not_running()?;
        verify_source_unchanged(save_path, expected_current_sha256)?;
        let backups = self.list_backups(save_path)?;
        let target = backups
            .into_iter()
            .find(|b| b.id == backup_id)
            .ok_or_else(|| GdError::BackupFailed(format!("backup '{backup_id}' not found")))?;

        let restore_bytes = fs::read(&target.backup_file)?;
        let restore_sha = sha256_hex(&restore_bytes);
        if restore_sha != target.original_sha256 {
            return Err(GdError::BackupFailed(
                "backup file checksum mismatch; aborting restore".to_string(),
            ));
        }

        let current_name = CharacterSave::from_file(save_path)
            .map(|c| c.header.name)
            .unwrap_or_else(|_| target.character_name.clone());
        let pre_restore_backup =
            self.create_backup(save_path, &current_name, &format!("Pre-restore before {}", target.id))?;

        atomic_write(save_path, &restore_bytes)?;
        Ok((pre_restore_backup, restore_sha))
    }

    pub fn rename_character_with_backup(
        &self,
        save_path: &Path,
        expected_source_sha256: &str,
        new_name: &str,
    ) -> Result<(BackupEntry, PathBuf, String)> {
        self.check_game_not_running()?;
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(GdError::ValidationFailed(
                "Character name cannot be empty.".to_string(),
            ));
        }
        if trimmed.len() > 32
            || trimmed
                .chars()
                .any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        {
            return Err(GdError::ValidationFailed(
                "Character name must be 1–32 characters and cannot contain Windows path symbols (\\ / : * ? \" < > |).".to_string(),
            ));
        }

        verify_source_unchanged(save_path, expected_source_sha256)?;
        let mut save = CharacterSave::from_file(save_path)?;
        if save.header.name == trimmed {
            return Err(GdError::ValidationFailed(
                "New character name is the same as the current name.".to_string(),
            ));
        }

        let char_dir = save_path
            .parent()
            .ok_or_else(|| GdError::BackupFailed("save file has no parent folder".to_string()))?;
        let parent_root = char_dir
            .parent()
            .ok_or_else(|| GdError::BackupFailed("character folder has no parent root".to_string()))?;
        let current_folder = char_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let target_folder = format!("_{trimmed}");
        let should_rename_dir =
            current_folder.starts_with('_') && !current_folder.eq_ignore_ascii_case(&target_folder);
        let target_dir = if should_rename_dir {
            let candidate = parent_root.join(&target_folder);
            if candidate.exists() {
                return Err(GdError::ValidationFailed(format!(
                    "A character folder named '{target_folder}' already exists."
                )));
            }
            candidate
        } else {
            char_dir.to_path_buf()
        };

        let old_name = save.header.name.clone();
        let backup = self.create_backup(
            save_path,
            &old_name,
            &format!("Pre-rename ({old_name} -> {trimmed})"),
        )?;

        save.header.name = trimmed.to_string();
        let encoded = save.to_bytes();
        let _ = CharacterSave::from_bytes(&encoded)?;
        atomic_write(save_path, &encoded)?;

        let final_save_path = if should_rename_dir {
            fs::rename(char_dir, &target_dir)?;
            target_dir.join(
                save_path
                    .file_name()
                    .unwrap_or_else(|| std::ffi::OsStr::new("player.gdc")),
            )
        } else {
            save_path.to_path_buf()
        };

        Ok((backup, final_save_path, sha256_hex(&encoded)))
    }

    fn prune_old_backups(&self, dir: &Path) -> Result<()> {
        let mut json_files: Vec<PathBuf> = fs::read_dir(dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        json_files.sort();
        while json_files.len() > self.retention_limit {
            let oldest = json_files.remove(0);
            let gdc = oldest.with_extension("gdc");
            let _ = fs::remove_file(&gdc);
            let _ = fs::remove_file(&oldest);
        }
        Ok(())
    }
}

pub fn verify_source_unchanged(save_path: &Path, expected_sha256: &str) -> Result<()> {
    let current = fs::read(save_path)?;
    let actual = sha256_hex(&current);
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err(GdError::SourceModifiedExternally {
            expected: expected_sha256.to_string(),
            actual,
        });
    }
    Ok(())
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "save".to_string());
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));
    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    if path.exists() {
        // On Windows, fs::rename can fail if destination exists on older filesystems; copy/remove fallback.
        if fs::rename(&tmp_path, path).is_err() {
            fs::copy(&tmp_path, path)?;
            let _ = fs::remove_file(&tmp_path);
        }
    } else {
        fs::rename(&tmp_path, path)?;
    }
    Ok(())
}

fn sanitize_component(input: &str) -> String {
    input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn is_grim_dawn_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let output = Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq Grim Dawn.exe", "/FO", "CSV", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(out) = output {
            let stdout = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            return stdout.contains("\"grim dawn.exe\"");
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}
