// src/presets.rs
//
// Preset management for Spectral Orgasm.
// Saves/loads human-readable JSON presets to the platform-appropriate user data directory.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use directories::ProjectDirs;
use nice_plug::context::gui::ParamSetter;
use serde::{Deserialize, Serialize};

use crate::params::SpectralOrgasmParams;

/// Current preset format version for forward compatibility.
const PRESET_VERSION: u32 = 1;

/// File extension for preset files.
const PRESET_EXT: &str = "json";

/// Name of the built-in preset that restores factory defaults.
pub const CLEAN_PRESET_NAME: &str = "Clean";

/// A single preset containing all parameter values.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub version: u32,
    pub name: String,
    pub description: Option<String>,
    pub params: BTreeMap<String, ParamValue>,
}

/// Parameter value that can represent FloatParam or BoolParam.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    Float(f32),
    Bool(bool),
}

impl Preset {
    /// Create a new preset from current parameter values.
    pub fn from_params(name: String, params: &SpectralOrgasmParams) -> Self {
        let mut map = BTreeMap::new();

        // Float parameters
        macro_rules! add_float {
            ($id:expr, $field:expr) => {
                map.insert($id.to_string(), ParamValue::Float($field.value()));
            };
        }

        // Bool parameters
        macro_rules! add_bool {
            ($id:expr, $field:expr) => {
                map.insert($id.to_string(), ParamValue::Bool($field.value()));
            };
        }

        // All float params
        add_float!("low_freq", params.low_freq);
        add_float!("high_freq", params.high_freq);
        add_float!("low_attack", params.low_attack);
        add_float!("low_sustain", params.low_sustain);
        add_float!("mid_attack", params.mid_attack);
        add_float!("mid_sustain", params.mid_sustain);
        add_float!("high_attack", params.high_attack);
        add_float!("high_sustain", params.high_sustain);
        add_float!("low_gain", params.low_gain);
        add_float!("mid_gain", params.mid_gain);
        add_float!("high_gain", params.high_gain);
        add_float!("attack_time", params.attack_time);
        add_float!("release_time", params.release_time);
        add_float!("low_fast_attack_mult", params.low_fast_attack_mult);
        add_float!("low_fast_release_mult", params.low_fast_release_mult);
        add_float!("low_slow_attack_mult", params.low_slow_attack_mult);
        add_float!("low_slow_release_mult", params.low_slow_release_mult);
        add_float!("mid_fast_attack_mult", params.mid_fast_attack_mult);
        add_float!("mid_fast_release_mult", params.mid_fast_release_mult);
        add_float!("mid_slow_attack_mult", params.mid_slow_attack_mult);
        add_float!("mid_slow_release_mult", params.mid_slow_release_mult);
        add_float!("high_fast_attack_mult", params.high_fast_attack_mult);
        add_float!("high_fast_release_mult", params.high_fast_release_mult);
        add_float!("high_slow_attack_mult", params.high_slow_attack_mult);
        add_float!("high_slow_release_mult", params.high_slow_release_mult);
        add_float!("input_gain", params.input_gain);
        add_float!("output_gain", params.output_gain);
        add_float!("mix", params.mix);
        add_float!("web_low_delay", params.web_low_delay);
        add_float!("web_low_feedback", params.web_low_feedback);
        add_float!("web_low_mix", params.web_low_mix);
        add_float!("web_mid_delay", params.web_mid_delay);
        add_float!("web_mid_feedback", params.web_mid_feedback);
        add_float!("web_mid_mix", params.web_mid_mix);
        add_float!("web_high_delay", params.web_high_delay);
        add_float!("web_high_feedback", params.web_high_feedback);
        add_float!("web_high_mix", params.web_high_mix);

        // All bool params
        add_bool!("web_mode", params.web_mode);
        add_bool!("delta", params.delta);
        add_bool!("safety_clip", params.safety_clip);
        add_bool!("dc_blocker", params.dc_blocker);
        add_bool!("low_solo", params.low_solo);
        add_bool!("mid_solo", params.mid_solo);
        add_bool!("high_solo", params.high_solo);
        add_bool!("low_bypass", params.low_bypass);
        add_bool!("mid_bypass", params.mid_bypass);
        add_bool!("high_bypass", params.high_bypass);

        Self {
            version: PRESET_VERSION,
            name,
            description: None,
            params: map,
        }
    }

    /// Factory-default state of every parameter — the built-in "Clean" preset.
    ///
    /// Built from a fresh `SpectralOrgasmParams`, so it always tracks whatever the
    /// declared defaults are; nothing is hardcoded here.
    pub fn clean() -> Self {
        let mut preset = Self::from_params(
            CLEAN_PRESET_NAME.to_string(),
            &SpectralOrgasmParams::default(),
        );
        preset.description = Some("Factory default state of every parameter.".to_string());
        preset
    }

    /// Apply this preset to the given parameters using a ParamSetter.
    pub fn apply(&self, params: &SpectralOrgasmParams, setter: &ParamSetter) {
        macro_rules! apply_float {
            ($id:expr, $field:expr) => {
                if let Some(ParamValue::Float(v)) = self.params.get($id) {
                    setter.begin_set_parameter($field);
                    setter.set_parameter($field, *v);
                    setter.end_set_parameter($field);
                }
            };
        }

        macro_rules! apply_bool {
            ($id:expr, $field:expr) => {
                if let Some(ParamValue::Bool(v)) = self.params.get($id) {
                    setter.begin_set_parameter($field);
                    setter.set_parameter($field, *v);
                    setter.end_set_parameter($field);
                }
            };
        }

        // All float params
        apply_float!("low_freq", &params.low_freq);
        apply_float!("high_freq", &params.high_freq);
        apply_float!("low_attack", &params.low_attack);
        apply_float!("low_sustain", &params.low_sustain);
        apply_float!("mid_attack", &params.mid_attack);
        apply_float!("mid_sustain", &params.mid_sustain);
        apply_float!("high_attack", &params.high_attack);
        apply_float!("high_sustain", &params.high_sustain);
        apply_float!("low_gain", &params.low_gain);
        apply_float!("mid_gain", &params.mid_gain);
        apply_float!("high_gain", &params.high_gain);
        apply_float!("attack_time", &params.attack_time);
        apply_float!("release_time", &params.release_time);
        apply_float!("low_fast_attack_mult", &params.low_fast_attack_mult);
        apply_float!("low_fast_release_mult", &params.low_fast_release_mult);
        apply_float!("low_slow_attack_mult", &params.low_slow_attack_mult);
        apply_float!("low_slow_release_mult", &params.low_slow_release_mult);
        apply_float!("mid_fast_attack_mult", &params.mid_fast_attack_mult);
        apply_float!("mid_fast_release_mult", &params.mid_fast_release_mult);
        apply_float!("mid_slow_attack_mult", &params.mid_slow_attack_mult);
        apply_float!("mid_slow_release_mult", &params.mid_slow_release_mult);
        apply_float!("high_fast_attack_mult", &params.high_fast_attack_mult);
        apply_float!("high_fast_release_mult", &params.high_fast_release_mult);
        apply_float!("high_slow_attack_mult", &params.high_slow_attack_mult);
        apply_float!("high_slow_release_mult", &params.high_slow_release_mult);
        apply_float!("input_gain", &params.input_gain);
        apply_float!("output_gain", &params.output_gain);
        apply_float!("mix", &params.mix);
        apply_float!("web_low_delay", &params.web_low_delay);
        apply_float!("web_low_feedback", &params.web_low_feedback);
        apply_float!("web_low_mix", &params.web_low_mix);
        apply_float!("web_mid_delay", &params.web_mid_delay);
        apply_float!("web_mid_feedback", &params.web_mid_feedback);
        apply_float!("web_mid_mix", &params.web_mid_mix);
        apply_float!("web_high_delay", &params.web_high_delay);
        apply_float!("web_high_feedback", &params.web_high_feedback);
        apply_float!("web_high_mix", &params.web_high_mix);

        // All bool params
        apply_bool!("web_mode", &params.web_mode);
        apply_bool!("delta", &params.delta);
        apply_bool!("safety_clip", &params.safety_clip);
        apply_bool!("dc_blocker", &params.dc_blocker);
        apply_bool!("low_solo", &params.low_solo);
        apply_bool!("mid_solo", &params.mid_solo);
        apply_bool!("high_solo", &params.high_solo);
        apply_bool!("low_bypass", &params.low_bypass);
        apply_bool!("mid_bypass", &params.mid_bypass);
        apply_bool!("high_bypass", &params.high_bypass);
    }

    /// Save preset to a JSON file.
    pub fn save_to_file(&self, path: &Path) -> anyhow::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Load preset from a JSON file.
    pub fn load_from_file(path: &Path) -> anyhow::Result<Self> {
        let json = fs::read_to_string(path)?;
        let preset: Preset = serde_json::from_str(&json)?;

        // Version check (for future migrations)
        if preset.version > PRESET_VERSION {
            anyhow::bail!("Preset version {} is newer than supported version {}", preset.version, PRESET_VERSION);
        }

        Ok(preset)
    }

    /// Sanitize a name for use as a filename.
    pub fn sanitize_filename(name: &str) -> String {
        name.chars()
            .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>()
            .trim()
            .to_string()
    }
}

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
            filename: saved_path.file_name().unwrap().to_string_lossy().to_string(),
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
    use std::sync::Arc;

    #[test]
    fn test_preset_roundtrip() {
        let params = Arc::new(SpectralOrgasmParams::default());
        let preset = Preset::from_params("Test Preset".to_string(), &params);

        // Serialize to JSON
        let json = serde_json::to_string_pretty(&preset).unwrap();
        assert!(json.contains("Test Preset"));
        assert!(json.contains("low_freq"));
        assert!(json.contains("version"));

        // Deserialize back
        let loaded: Preset = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.name, "Test Preset");
        assert_eq!(loaded.version, PRESET_VERSION);
    }

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(Preset::sanitize_filename("Clean Name"), "Clean Name");
        assert_eq!(Preset::sanitize_filename("Name/With\\Slashes"), "Name_With_Slashes");
        assert_eq!(Preset::sanitize_filename("Name:With*Bad?Chars"), "Name_With_Bad_Chars");
        assert_eq!(Preset::sanitize_filename("  Trim  "), "Trim");
    }

    /// A unique scratch directory per test, so parallel test threads never collide.
    fn scratch_dir(tag: &str) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "spectral_orgasm_presets_{}_{}_{}",
            tag,
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_clean_preset_matches_factory_defaults() {
        let clean = Preset::clean();
        let reference = Preset::from_params(
            "Reference".to_string(),
            &SpectralOrgasmParams::default(),
        );

        assert_eq!(clean.name, CLEAN_PRESET_NAME);
        assert!(clean.description.is_some(), "Clean should describe itself");
        assert_eq!(
            clean.params.len(),
            reference.params.len(),
            "Clean must carry every parameter"
        );

        for (id, expected) in &reference.params {
            match (clean.params.get(id), expected) {
                (Some(ParamValue::Float(got)), ParamValue::Float(want)) => {
                    assert_eq!(got, want, "float param `{id}` is not at its default");
                }
                (Some(ParamValue::Bool(got)), ParamValue::Bool(want)) => {
                    assert_eq!(got, want, "bool param `{id}` is not at its default");
                }
                _ => panic!("param `{id}` missing from the Clean preset"),
            }
        }
    }

    /// Developer utility: regenerate the checked-in pre-hardening `Clean` preset fixture.
    ///
    /// `src/presets.rs` and every parameter default are unchanged from the `pre-hardening`
    /// tag; the only later change to `params.rs` added display formatters. `Preset::clean()`
    /// therefore reproduces the pre-hardening preset values exactly.
    #[test]
    #[ignore = "developer utility: regenerates tests/fixtures/clean-v1.json"]
    fn regenerate_clean_fixture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clean-v1.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        Preset::clean().save_to_file(&path).unwrap();
    }

    /// The fixture is a preset file written by the pre-hardening build. It must still load,
    /// carry every parameter, and survive a JSON round-trip without changing a value.
    #[test]
    fn pre_hardening_clean_preset_loads_and_round_trips() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clean-v1.json");
        let fixture = Preset::load_from_file(&path).expect("pre-hardening fixture must load");

        assert_eq!(fixture.version, PRESET_VERSION);
        assert_eq!(fixture.name, CLEAN_PRESET_NAME);
        assert_eq!(
            fixture.params.len(),
            41,
            "the pre-hardening fixture must still carry its original 41 keys"
        );

        // Every key in the old file still has the same default, so loading it reproduces
        // the sound. Keys added after v1 (the solo/bypass flags) are simply absent and
        // therefore stay at their defaults.
        let defaults = Preset::clean().params;
        for (id, expected) in &fixture.params {
            assert_eq!(
                defaults.get(id),
                Some(expected),
                "default for `{id}` changed since the fixture was written"
            );
        }
        for id in [
            "low_solo",
            "mid_solo",
            "high_solo",
            "low_bypass",
            "mid_bypass",
            "high_bypass",
        ] {
            assert!(!fixture.params.contains_key(id), "v1 fixture must not contain `{id}`");
            assert_eq!(
                defaults.get(id),
                Some(&ParamValue::Bool(false)),
                "`{id}` must default to false for old presets"
            );
        }

        let original: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let resaved: serde_json::Value =
            serde_json::to_value(&fixture).unwrap();
        assert_eq!(original, resaved, "preset must round-trip without changes");
    }

    #[test]
    fn routing_flags_are_saved_and_round_trip() {
        let ids = [
            "low_solo",
            "mid_solo",
            "high_solo",
            "low_bypass",
            "mid_bypass",
            "high_bypass",
        ];
        let params = SpectralOrgasmParams::default();
        let mut preset = Preset::from_params("Routing".to_string(), &params);

        for id in ids {
            assert_eq!(
                preset.params.get(id),
                Some(&ParamValue::Bool(false)),
                "from_params must save `{id}`"
            );
            preset.params.insert(id.to_string(), ParamValue::Bool(true));
        }

        let json = serde_json::to_string_pretty(&preset).unwrap();
        let loaded: Preset = serde_json::from_str(&json).unwrap();
        for id in ids {
            assert_eq!(
                loaded.params.get(id),
                Some(&ParamValue::Bool(true)),
                "`{id}` must survive a JSON round-trip"
            );
        }
    }

    #[test]
    fn test_clean_preset_roundtrips_through_json() {
        let dir = scratch_dir("clean_json");
        let path = dir.join("Clean.json");
        Preset::clean().save_to_file(&path).unwrap();
        let loaded = Preset::load_from_file(&path).unwrap();

        assert_eq!(loaded.name, CLEAN_PRESET_NAME);
        assert_eq!(loaded.params.len(), Preset::clean().params.len());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_ensure_clean_preset_seeds_and_never_overwrites() {
        let dir = scratch_dir("seed");
        let path = dir.join("Clean.json");
        assert!(!path.exists(), "scratch dir should start empty");

        // Fresh instance → the preset is created for us.
        ensure_clean_preset(&dir);
        assert!(path.exists(), "a fresh instance must ship a Clean preset");
        assert_eq!(Preset::load_from_file(&path).unwrap().name, CLEAN_PRESET_NAME);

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
            Preset::load_from_file(&path).unwrap().description.as_deref(),
            Some("user's own file"),
            "an existing Clean preset must never be overwritten"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}