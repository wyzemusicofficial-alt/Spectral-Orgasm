// src/presets/library.rs
//
// The preset folder: converting old files, seeding, listing, loading, saving, deleting and
// importing.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use super::factory::{FACTORY_PRESETS, PREVIOUS_FACTORY_PRESETS};
use super::format::{write_replacing, Preset, LEGACY_PRESET_EXT, PRESET_EXT};

/// Names of the shipped presets already added to the preset folder, one per line. It sits
/// beside the folder rather than in it, so emptying the folder does not bring them back.
const SEEDED_RECORD: &str = "seeded-presets.txt";

/// Add each shipped preset to `preset_dir` once: one the user later deletes stays deleted.
/// One still as an earlier version shipped it is updated; a changed file is never replaced.
///
/// Best-effort, so that a read-only data directory cannot stop the editor from opening.
fn seed_presets(preset_dir: &Path, record: &Path) {
    let recorded = fs::read_to_string(record).unwrap_or_default();
    let mut seeded: BTreeSet<String> = recorded.lines().map(str::to_string).collect();

    let clean = Preset::clean().encode();
    for bytes in std::iter::once(clean.as_slice()).chain(FACTORY_PRESETS) {
        let Ok(preset) = Preset::decode(bytes) else {
            continue;
        };
        let filename = format!("{}.{}", Preset::sanitize_filename(&preset.name), PRESET_EXT);
        let path = preset_dir.join(filename);
        let wanted = if path.exists() {
            is_as_previously_shipped(&path)
        } else {
            !seeded.contains(&preset.name)
        };
        // Recorded only once written, so a failed write is tried again.
        if !wanted || write_replacing(&path, bytes).is_ok() {
            seeded.insert(preset.name);
        }
    }

    let names: String = seeded.iter().map(|name| format!("{name}\n")).collect();
    if names != recorded {
        let _ = write_replacing(record, names.as_bytes());
    }
}
/// Whether the file at `path` still holds exactly what an earlier version shipped.
fn is_as_previously_shipped(path: &Path) -> bool {
    let Ok(found) = Preset::load_from_file(path) else {
        return false;
    };
    PREVIOUS_FACTORY_PRESETS
        .iter()
        .filter_map(|bytes| Preset::decode(bytes).ok())
        .any(|old| {
            old.name == found.name
                && old.description == found.description
                && old.params == found.params
        })
}

/// `path` with `.bak` appended, numbered so that an earlier backup is never replaced.
fn backup_path(path: &Path) -> PathBuf {
    let mut number = 1;
    loop {
        let mut backup = path.as_os_str().to_owned();
        backup.push(if number == 1 {
            ".bak".to_string()
        } else {
            format!(".{number}.bak")
        });
        let backup = PathBuf::from(backup);
        if !backup.exists() {
            return backup;
        }
        number += 1;
    }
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
        let mut library = Self::at(dir);
        // Before seeding, so a converted file the user changed counts as theirs.
        library.convert_legacy();
        seed_presets(&library.dir, &proj_dirs.data_dir().join(SEEDED_RECORD));
        library.refresh();

        Ok(library)
    }

    /// Convert each `.json` preset an earlier version left in the folder, then rename it to
    /// `.json.bak` so that deleting the converted preset is final. Nothing is replaced, and
    /// a file that cannot be read or converted is left as it is.
    fn convert_legacy(&self) {
        let Ok(files) = fs::read_dir(&self.dir) else {
            return;
        };
        // Collected first: converting adds files to the folder being read.
        let mut legacy: Vec<PathBuf> = files
            .filter_map(|file| Some(file.ok()?.path()))
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(LEGACY_PRESET_EXT))
            })
            .collect();
        legacy.sort();

        for path in legacy {
            if self.import_file(&path).is_ok() {
                let _ = fs::rename(&path, backup_path(&path));
            }
        }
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

    /// Read the folder again after files changed outside the plugin. A selection whose file
    /// no longer loads is cleared.
    pub(crate) fn rescan(&mut self) {
        // The whole folder may have been deleted.
        let _ = fs::create_dir_all(&self.dir);
        self.convert_legacy();
        self.refresh();
        if self.selected_name().is_none() {
            self.selected = None;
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
    use crate::presets::format::{CLEAN_PRESET_NAME, PRESET_EXT, PRESET_VERSION};
    use crate::presets::{scratch_dir, ParamValue};
    use std::collections::BTreeMap;

    /// A scratch data directory: the preset folder and the record beside it.
    fn scratch_library(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let data = scratch_dir(tag);
        let dir = data.join("presets");
        fs::create_dir_all(&dir).unwrap();
        let record = data.join(SEEDED_RECORD);
        (data, dir, record)
    }

    #[test]
    fn shipped_presets_are_seeded_and_never_overwritten() {
        let (data, dir, record) = scratch_library("seed");
        seed_presets(&dir, &record);

        let library = PresetLibrary::at(dir.clone());
        assert_eq!(library.entries().len(), FACTORY_PRESETS.len() + 1);
        let clean = Preset::load_from_file(&dir.join(format!("Clean.{PRESET_EXT}"))).unwrap();
        assert_eq!(clean.name, CLEAN_PRESET_NAME);

        // Neither a readable file the user replaced nor an unreadable one is written over.
        let replaced = Preset {
            version: PRESET_VERSION,
            name: CLEAN_PRESET_NAME.to_string(),
            description: Some("user's own file".to_string()),
            params: BTreeMap::new(),
        };
        replaced
            .save_to_file(&dir.join(format!("Clean.{PRESET_EXT}")))
            .unwrap();
        let mine = dir.join(format!("Drum Punch.{PRESET_EXT}"));
        fs::write(&mine, "mine").unwrap();
        seed_presets(&dir, &record);

        let clean = Preset::load_from_file(&dir.join(format!("Clean.{PRESET_EXT}"))).unwrap();
        assert_eq!(clean.description.as_deref(), Some("user's own file"));
        assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");

        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn deleted_shipped_presets_stay_deleted() {
        let (data, dir, record) = scratch_library("seed_deleted");
        seed_presets(&dir, &record);

        for name in file_names(&dir) {
            fs::remove_file(dir.join(name)).unwrap();
        }
        seed_presets(&dir, &record);
        assert_eq!(file_names(&dir), [""; 0]);

        // A preset a later version adds is not in the record yet, so it still arrives.
        let recorded = fs::read_to_string(&record).unwrap();
        fs::write(&record, recorded.replace("Slow Glue\n", "")).unwrap();
        seed_presets(&dir, &record);
        assert_eq!(file_names(&dir), [format!("Slow Glue.{PRESET_EXT}")]);

        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn untouched_factory_presets_are_updated_and_edited_ones_are_kept() {
        let (data, dir, record) = scratch_library("factory_update");
        let old = |index: usize| Preset::decode(PREVIOUS_FACTORY_PRESETS[index]).unwrap();
        let path = |name: &str| dir.join(format!("{name}.{PRESET_EXT}"));
        let untouched = old(0);
        untouched.save_to_file(&path(&untouched.name)).unwrap();
        let mut edited = old(1);
        edited.description = Some("mine now".to_string());
        edited.save_to_file(&path(&edited.name)).unwrap();

        seed_presets(&dir, &record);

        let read = |name: &str| Preset::load_from_file(&path(name)).unwrap();
        assert!(read(&untouched.name).params.contains_key("low_pump"));
        assert_eq!(read(&edited.name).description.as_deref(), Some("mine now"));

        let _ = fs::remove_dir_all(&data);
    }
    fn file_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn legacy_json(name: &str, description: &str) -> String {
        format!(
            r#"{{"version": 1, "name": "{name}", "description": "{description}",
                "params": {{"low_attack": 3, "mix": 50.0, "web_mode": true}}}}"#
        )
    }

    #[test]
    fn legacy_presets_are_converted_once_and_kept_as_backups() {
        let dir = scratch_dir("convert");
        fs::write(dir.join("Mine.json"), legacy_json("Mine", "old")).unwrap();
        fs::write(dir.join("Broken.json"), "not a preset").unwrap();
        let library = PresetLibrary::at(dir.clone());

        library.convert_legacy();

        assert_eq!(
            file_names(&dir),
            ["Broken.json", "Mine.json.bak", "Mine.sopreset"]
        );
        let converted = Preset::load_from_file(&dir.join("Mine.sopreset")).unwrap();
        assert_eq!(converted.description.as_deref(), Some("old"));
        assert_eq!(converted.params["low_attack"], ParamValue::Int(3));
        assert_eq!(converted.params["mix"], ParamValue::Float(50.0));
        assert_eq!(converted.params["web_mode"], ParamValue::Bool(true));

        // Deleting the converted preset is final.
        fs::remove_file(dir.join("Mine.sopreset")).unwrap();
        library.convert_legacy();
        assert_eq!(file_names(&dir), ["Broken.json", "Mine.json.bak"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn converting_replaces_neither_a_preset_nor_a_backup() {
        let dir = scratch_dir("convert_taken");
        let library = PresetLibrary::at(dir.clone());
        fs::write(dir.join("Mine.json"), legacy_json("Mine", "first")).unwrap();
        library.convert_legacy();
        // An earlier build saved the same name again.
        fs::write(dir.join("Mine.json"), legacy_json("Mine", "second")).unwrap();
        library.convert_legacy();

        assert_eq!(
            file_names(&dir),
            [
                "Mine 2.sopreset",
                "Mine.json.2.bak",
                "Mine.json.bak",
                "Mine.sopreset"
            ]
        );
        let description = |name: &str| Preset::load_from_file(&dir.join(name)).unwrap().description;
        assert_eq!(description("Mine.sopreset").as_deref(), Some("first"));
        assert_eq!(description("Mine 2.sopreset").as_deref(), Some("second"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_legacy_preset_can_still_be_imported() {
        let folder = scratch_dir("import_legacy_library");
        let downloads = scratch_dir("import_legacy_downloads");
        let source = downloads.join("Old.json");
        fs::write(&source, legacy_json("Old", "shared")).unwrap();
        let library = PresetLibrary::at(folder.clone());

        assert_eq!(
            library.import_file(&source).unwrap().filename,
            "Old.sopreset"
        );
        assert!(source.exists(), "an import leaves its source alone");

        let _ = fs::remove_dir_all(&folder);
        let _ = fs::remove_dir_all(&downloads);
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
        let theirs = downloads.join("Punchy.sopreset");
        named("theirs").save_to_file(&theirs).unwrap();

        let first = library.import_file(&theirs).unwrap();
        assert_eq!(first.name, "Punchy 2");
        assert_eq!(first.filename, "Punchy 2.sopreset");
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
