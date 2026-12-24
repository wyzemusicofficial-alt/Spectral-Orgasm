// src/presets/library.rs
//
// The preset folder: seeding, listing, loading, saving, deleting and importing.

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use super::factory::{FACTORY_PRESETS, PREVIOUS_FACTORY_PRESETS};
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
/// Called every time the library is opened, so a freshly installed plugin always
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

/// Write each shipped preset that is missing or still as an earlier version shipped it. A
/// file the user changed is never overwritten, and a deleted one comes back the next time.
fn ensure_factory_presets(preset_dir: &Path) {
    for json in FACTORY_PRESETS {
        let Ok(preset) = serde_json::from_str::<Preset>(json) else {
            continue;
        };
        let filename = format!("{}.{}", Preset::sanitize_filename(&preset.name), PRESET_EXT);
        let path = preset_dir.join(filename);
        if !path.exists() || is_as_previously_shipped(&path) {
            // Best-effort, as for "Clean".
            let _ = fs::write(path, json);
        }
    }
}

/// Whether the file at `path` still holds exactly what an earlier version shipped.
fn is_as_previously_shipped(path: &Path) -> bool {
    let Ok(found) = Preset::load_from_file(path) else {
        return false;
    };
    PREVIOUS_FACTORY_PRESETS
        .iter()
        .filter_map(|json| serde_json::from_str::<Preset>(json).ok())
        .any(|old| {
            old.name == found.name
                && old.description == found.description
                && old.params == found.params
        })
}

/// A row of the preset list.
pub(crate) struct PresetEntry {
    pub(crate) name: String,
    pub(crate) filename: String,
}

impl PresetEntry {
    fn new(name: String, path: &Path) -> Self {
        let filename = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        Self { name, filename }
    }
}

/// The preset folder as the preset strip sees it: a sorted list and a selection.
///
/// Every change made through it refreshes the list. GUI thread only: it does file I/O.
pub(crate) struct PresetLibrary {
    dir: PathBuf,
    entries: Vec<PresetEntry>,
    /// Filename of the selected preset. It can name a file that no longer loads.
    selected: Option<String>,
}

impl PresetLibrary {
    /// The library in the user's data directory, seeded with the shipped presets.
    pub(crate) fn open() -> anyhow::Result<Self> {
        let proj_dirs = ProjectDirs::from("com", "Wyz3Music", "Spectral Orgasm")
            .ok_or_else(|| anyhow::anyhow!("Could not determine user data directory"))?;

        let dir = proj_dirs.data_dir().join("presets");
        fs::create_dir_all(&dir)?;
        ensure_clean_preset(&dir);
        ensure_factory_presets(&dir);

        Ok(Self::at(dir))
    }

    /// The library over any directory, without seeding it.
    pub(crate) fn at(dir: PathBuf) -> Self {
        let mut library = Self {
            dir,
            entries: Vec::new(),
            selected: None,
        };
        library.refresh();
        library
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Presets sorted by name, ignoring case.
    pub(crate) fn entries(&self) -> &[PresetEntry] {
        &self.entries
    }

    /// Filename of the selected preset.
    pub(crate) fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Name of the selected preset, if it is still listed.
    pub(crate) fn selected_name(&self) -> Option<&str> {
        let selected = self.selected()?;
        self.entries
            .iter()
            .find(|entry| entry.filename == selected)
            .map(|entry| entry.name.as_str())
    }

    /// Select the entry at `index` and read it. It stays selected if reading fails.
    pub(crate) fn load(&mut self, index: usize) -> Option<Preset> {
        let filename = self.entries.get(index)?.filename.clone();
        let preset = Preset::load_from_file(&self.dir.join(&filename)).ok();
        self.selected = Some(filename);
        preset
    }

    /// Write `preset` under its name, replacing a file of that name, and clear the
    /// selection. Returns whether it was written.
    pub(crate) fn save(&mut self, preset: &Preset) -> bool {
        let saved = self.write(preset).is_ok();
        if saved {
            self.selected = None;
            self.refresh();
        }
        saved
    }

    /// Permanently delete the selected preset's file.
    pub(crate) fn delete_selected(&mut self) {
        let Some(filename) = self.selected.as_ref() else {
            return;
        };
        let path = self.dir.join(filename);
        if !path.exists() || fs::remove_file(path).is_ok() {
            self.selected = None;
            self.refresh();
        }
    }

    /// Copy a preset file into the library. The selection does not change.
    pub(crate) fn import(&mut self, source: &Path) {
        if self.import_file(source).is_ok() {
            self.refresh();
        }
    }

    /// Re-read the directory, keeping the old list if it cannot be read.
    fn refresh(&mut self) {
        if let Ok(entries) = self.scan() {
            self.entries = entries;
        }
    }

    fn scan(&self) -> anyhow::Result<Vec<PresetEntry>> {
        let mut entries = Vec::new();

        for entry in fs::read_dir(&self.dir)? {
            let path = entry?.path();

            if path.extension().and_then(|s| s.to_str()) == Some(PRESET_EXT) {
                if let Ok(preset) = Preset::load_from_file(&path) {
                    entries.push(PresetEntry::new(preset.name, &path));
                }
            }
        }

        entries.sort_by_key(|entry| entry.name.to_lowercase());
        Ok(entries)
    }

    /// An import never replaces a different preset: a taken name gets a number
    /// (`Punchy 2`). A file already in the library, or identical to the preset of that
    /// name, is not copied again.
    fn import_file(&self, source: &Path) -> anyhow::Result<PresetEntry> {
        let mut preset = Preset::load_from_file(source)?;
        if self.is_listed_file(source) {
            return Ok(PresetEntry::new(preset.name, source));
        }

        let original = preset.name.clone();
        let mut number = 1;
        loop {
            let path = self.path_for(&preset.name);
            if !path.exists() {
                break;
            }
            let same = Preset::load_from_file(&path).is_ok_and(|existing| {
                existing.params == preset.params && existing.description == preset.description
            });
            if same {
                return Ok(PresetEntry::new(preset.name, &path));
            }
            number += 1;
            preset.name = format!("{original} {number}");
        }

        let path = self.write(&preset)?;
        Ok(PresetEntry::new(preset.name, &path))
    }

    fn write(&self, preset: &Preset) -> anyhow::Result<PathBuf> {
        let path = self.path_for(&preset.name);
        preset.save_to_file(&path)?;
        Ok(path)
    }

    fn path_for(&self, name: &str) -> PathBuf {
        let filename = format!("{}.{}", Preset::sanitize_filename(name), PRESET_EXT);
        self.dir.join(filename)
    }

    /// Whether `path` is already one of the files the list reads.
    fn is_listed_file(&self, path: &Path) -> bool {
        let parent = path.parent().and_then(|dir| dir.canonicalize().ok());
        path.extension().and_then(|s| s.to_str()) == Some(PRESET_EXT)
            && parent.is_some()
            && parent == self.dir.canonicalize().ok()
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

    #[test]
    fn factory_presets_are_seeded_and_never_overwritten() {
        let dir = scratch_dir("factory");
        let library = PresetLibrary::at(dir.clone());
        ensure_factory_presets(&dir);
        assert_eq!(library.scan().unwrap().len(), FACTORY_PRESETS.len());

        let mine = dir.join(format!("Drum Punch.{PRESET_EXT}"));
        fs::write(&mine, "mine").unwrap();
        ensure_factory_presets(&dir);
        assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn untouched_factory_presets_are_updated_and_edited_ones_are_kept() {
        let dir = scratch_dir("factory_update");
        let old =
            |index: usize| serde_json::from_str::<Preset>(PREVIOUS_FACTORY_PRESETS[index]).unwrap();
        let path = |name: &str| dir.join(format!("{name}.{PRESET_EXT}"));
        let untouched = old(0);
        untouched.save_to_file(&path(&untouched.name)).unwrap();
        let mut edited = old(1);
        edited.description = Some("mine now".to_string());
        edited.save_to_file(&path(&edited.name)).unwrap();

        ensure_factory_presets(&dir);

        let read = |name: &str| Preset::load_from_file(&path(name)).unwrap();
        assert!(read(&untouched.name).params.contains_key("low_pump"));
        assert_eq!(read(&edited.name).description.as_deref(), Some("mine now"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_never_replaces_a_different_preset() {
        let folder = scratch_dir("import_library");
        let downloads = scratch_dir("import_downloads");
        let library = PresetLibrary::at(folder.clone());
        let named = |description: &str| Preset {
            version: PRESET_VERSION,
            name: "Punchy".to_string(),
            description: Some(description.to_string()),
            params: BTreeMap::new(),
        };
        let mine = library.write(&named("mine")).unwrap();
        let theirs = downloads.join("Punchy.json");
        named("theirs").save_to_file(&theirs).unwrap();

        let first = library.import_file(&theirs).unwrap();
        assert_eq!(first.name, "Punchy 2");
        assert_eq!(first.filename, "Punchy 2.json");
        assert_eq!(
            Preset::load_from_file(&mine)
                .unwrap()
                .description
                .as_deref(),
            Some("mine"),
            "the user's preset must survive"
        );

        // The same download again, and a file picked from the folder itself.
        assert_eq!(library.import_file(&theirs).unwrap().name, "Punchy 2");
        assert_eq!(library.import_file(&mine).unwrap().name, "Punchy");
        assert_eq!(library.scan().unwrap().len(), 2);

        let _ = fs::remove_dir_all(&folder);
        let _ = fs::remove_dir_all(&downloads);
    }
}
