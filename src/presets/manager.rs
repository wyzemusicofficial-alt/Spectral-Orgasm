// src/presets/manager.rs
//
// On-disk preset directory management and the thread-safe wrapper used by the editor.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use directories::ProjectDirs;

use super::format::{Preset, CLEAN_PRESET_NAME, PRESET_EXT};

/// Full path of the built-in "Clean" preset inside `preset_dir`.
fn clean_preset_path(preset_dir: &Path) -> PathBuf {
    preset_dir.join(format!(
        "{}.{}",
        Preset::sanitize_filename(CLEAN_PRESET_NAME),
        PRESET_EXT
    ))
}

/// Seed the built-in "Clean" preset when it is missing.
///
/// Called every time a preset manager starts up, so a freshly installed plugin always
/// ships a preset that brings the whole plugin back to its default state. A file that
/// already exists is never overwritten: if the user replaced `Clean.json`, theirs wins.
fn ensure_clean_preset(preset_dir: &Path) {
    let path = clean_preset_path(preset_dir);
    if !path.exists() {
        // A write failure (e.g. a read-only data directory) must not stop the editor
        // from opening, so seeding is best-effort.
        let _ = Preset::clean().save_to_file(&path);
    }
}

/// Preset manager handles the preset directory and file operations.
pub struct PresetManager {
    preset_dir: PathBuf,
}

impl PresetManager {
    /// Create a new preset manager using the platform-appropriate user data directory.
    pub fn new() -> anyhow::Result<Self> {
        let proj_dirs = ProjectDirs::from("com", "Wyz3Music", "Spectral Orgasm")
            .ok_or_else(|| anyhow::anyhow!("Could not determine user data directory"))?;

        let preset_dir = proj_dirs.data_dir().join("presets");
        fs::create_dir_all(&preset_dir)?;
        ensure_clean_preset(&preset_dir);

        Ok(Self { preset_dir })
    }

    /// Get the preset directory path.
    pub fn preset_dir(&self) -> &Path {
        &self.preset_dir
    }

    /// List all available presets (sorted by name).
    pub fn list_presets(&self) -> anyhow::Result<Vec<PresetInfo>> {
        let mut presets = Vec::new();

        for entry in fs::read_dir(&self.preset_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.extension().and_then(|s| s.to_str()) == Some(PRESET_EXT) {
                if let Ok(preset) = Preset::load_from_file(&path) {
                    presets.push(PresetInfo {
                        name: preset.name.clone(),
                        filename: path.file_name().unwrap().to_string_lossy().to_string(),
                        description: preset.description,
                        path: path.clone(),
                    });
                }
            }
        }

        presets.sort_by_key(|a| a.name.to_lowercase());
        Ok(presets)
    }

    /// Save a preset to the preset directory.
    pub fn save_preset(&self, preset: &Preset) -> anyhow::Result<PathBuf> {
        let filename = format!("{}.{}", Preset::sanitize_filename(&preset.name), PRESET_EXT);
        let path = self.preset_dir.join(&filename);
        preset.save_to_file(&path)?;
        Ok(path)
    }

    /// Delete a preset by filename.
    pub fn delete_preset(&self, filename: &str) -> anyhow::Result<()> {
        let path = self.preset_dir.join(filename);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Load a preset by filename.
    pub fn load_preset(&self, filename: &str) -> anyhow::Result<Preset> {
        let path = self.preset_dir.join(filename);
        Preset::load_from_file(&path)
    }

    /// Import a preset from an arbitrary file path (copies to preset dir).
    pub fn import_preset(&self, source_path: &Path) -> anyhow::Result<PresetInfo> {
        let preset = Preset::load_from_file(source_path)?;
        let saved_path = self.save_preset(&preset)?;

        Ok(PresetInfo {
            name: preset.name,
            filename: saved_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string(),
            description: preset.description,
            path: saved_path,
        })
    }
}

/// Lightweight preset info for UI display.
#[derive(Debug, Clone)]
pub struct PresetInfo {
    pub name: String,
    pub filename: String,
    pub description: Option<String>,
    pub path: PathBuf,
}

/// Thread-safe wrapper for use in the editor.
#[derive(Clone)]
pub struct SharedPresetManager(pub Arc<std::sync::Mutex<PresetManager>>);

impl SharedPresetManager {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self(Arc::new(std::sync::Mutex::new(PresetManager::new()?))))
    }

    pub fn list_presets(&self) -> anyhow::Result<Vec<PresetInfo>> {
        self.0.lock().unwrap().list_presets()
    }

    pub fn save_preset(&self, preset: &Preset) -> anyhow::Result<PathBuf> {
        self.0.lock().unwrap().save_preset(preset)
    }

    pub fn delete_preset(&self, filename: &str) -> anyhow::Result<()> {
        self.0.lock().unwrap().delete_preset(filename)
    }

    pub fn load_preset(&self, filename: &str) -> anyhow::Result<Preset> {
        self.0.lock().unwrap().load_preset(filename)
    }

    pub fn import_preset(&self, source_path: &Path) -> anyhow::Result<PresetInfo> {
        self.0.lock().unwrap().import_preset(source_path)
    }

    pub fn preset_dir(&self) -> PathBuf {
        self.0.lock().unwrap().preset_dir().to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::format::{PRESET_EXT, PRESET_VERSION};
    use crate::presets::scratch_dir;
    use std::collections::BTreeMap;

    #[test]
    fn test_ensure_clean_preset_seeds_and_never_overwrites() {
        let dir = scratch_dir("seed");
        let path = dir.join(format!("Clean.{PRESET_EXT}"));
        assert!(!path.exists(), "scratch dir should start empty");

        // Fresh instance → the preset is created for us.
        ensure_clean_preset(&dir);
        assert!(path.exists(), "a fresh instance must ship a Clean preset");
        assert_eq!(
            Preset::load_from_file(&path).unwrap().name,
            CLEAN_PRESET_NAME
        );

        // Seeding again is a no-op …
        ensure_clean_preset(&dir);

        // … and a file the user replaced is left alone.
        let replaced = Preset {
            version: PRESET_VERSION,
            name: CLEAN_PRESET_NAME.to_string(),
            description: Some("user's own file".to_string()),
            params: BTreeMap::new(),
        };
        replaced.save_to_file(&path).unwrap();
        ensure_clean_preset(&dir);
        assert_eq!(
            Preset::load_from_file(&path)
                .unwrap()
                .description
                .as_deref(),
            Some("user's own file"),
            "an existing Clean preset must never be overwritten"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
