// src/presets/format.rs
//
// The `.sopreset` preset format (protobuf, `src/presets/preset.proto`) and parameter mapping for
// Spectral Orgasm. JSON is only read, to bring in presets saved by earlier versions.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;

use nice_plug::context::gui::ParamSetter;
use nice_plug::params::internals::ParamPtr;
use nice_plug::prelude::{BoolParam, FloatParam, IntParam, Param, Params};
use prost::Message;
use serde::Deserialize;

use crate::params::SpectralOrgasmParams;

// Generated code. The `oneof` variants are all named `...Value` after their schema fields.
#[allow(clippy::enum_variant_names)]
mod proto {
    include!(concat!(env!("OUT_DIR"), "/spectral_orgasm.presets.rs"));
}

/// Current preset format version for forward compatibility.
pub(crate) const PRESET_VERSION: u32 = 1;

/// File extension for preset files.
pub(crate) const PRESET_EXT: &str = "sopreset";

/// File extension of the presets earlier versions saved.
pub(crate) const LEGACY_PRESET_EXT: &str = "json";

/// Name of the built-in preset that restores factory defaults.
pub const CLEAN_PRESET_NAME: &str = "Clean";

/// A single preset containing all parameter values.
#[derive(Debug, Clone, Deserialize)]
pub struct Preset {
    pub version: u32,
    pub name: String,
    pub description: Option<String>,
    pub params: BTreeMap<String, ParamValue>,
}

/// Parameter value that can represent FloatParam, IntParam or BoolParam.
/// `Int` is listed before `Float` so whole-number values in legacy JSON read as integers.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    Int(i32),
    Float(f32),
    Bool(bool),
}

/// A declared parameter with its concrete type.
enum TypedParam<'a> {
    Float(&'a FloatParam),
    Bool(&'a BoolParam),
    Int(&'a IntParam),
}

/// Every declared parameter, typed, in declaration order. A parameter kind with no
/// [`ParamValue`] is left out. Allocates, so editor code only.
fn typed_params(params: &SpectralOrgasmParams) -> Vec<(String, TypedParam<'_>)> {
    params
        .param_map()
        .into_iter()
        .filter_map(|(id, ptr, _group)| {
            // SAFETY: `param_map()` returns pointers to parameters owned by `params`, which
            // stays borrowed for as long as the returned references live.
            let param = unsafe {
                match ptr {
                    ParamPtr::FloatParam(param) => TypedParam::Float(&*param),
                    ParamPtr::BoolParam(param) => TypedParam::Bool(&*param),
                    ParamPtr::IntParam(param) => TypedParam::Int(&*param),
                    _ => return None,
                }
            };
            Some((id, param))
        })
        .collect()
}

/// Write through a temporary file, so that an interrupted save leaves the old file whole.
pub(crate) fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let temporary = Path::new(&temporary);

    let written = fs::File::create(temporary)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(temporary);
    }
    written
}

/// One balanced host gesture.
fn gesture<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

impl Preset {
    /// Create a new preset from current parameter values.
    pub fn from_params(name: String, params: &SpectralOrgasmParams) -> Self {
        let map = typed_params(params)
            .into_iter()
            .map(|(id, param)| {
                let value = match param {
                    TypedParam::Float(param) => ParamValue::Float(param.value()),
                    TypedParam::Bool(param) => ParamValue::Bool(param.value()),
                    TypedParam::Int(param) => ParamValue::Int(param.value()),
                };
                (id, value)
            })
            .collect();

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
    ///
    /// Every declared parameter is restored to its factory default first, then any
    /// key present in the preset with the matching type is overlaid. Each parameter
    /// receives exactly one balanced begin/set/end gesture, so the result depends
    /// only on the preset contents and the declared defaults (never on the session
    /// state before the load). Floats are sent first, then bools, then ints, each in
    /// declaration order.
    pub fn apply(&self, params: &SpectralOrgasmParams, setter: &ParamSetter) {
        let mut typed = typed_params(params);
        // Stable, so declaration order survives within each kind.
        typed.sort_by_key(|(_, param)| match param {
            TypedParam::Float(_) => 0,
            TypedParam::Bool(_) => 1,
            TypedParam::Int(_) => 2,
        });

        for (id, param) in typed {
            let stored = self.params.get(&id);
            match param {
                TypedParam::Float(param) => {
                    let value = match stored {
                        Some(ParamValue::Float(v)) => *v,
                        // Older/hand-edited JSON may write a whole-number float without a
                        // decimal point, and converting such a file keeps it an Int.
                        Some(ParamValue::Int(v)) => *v as f32,
                        _ => param.default_plain_value(),
                    };
                    gesture(setter, param, value);
                }
                TypedParam::Bool(param) => {
                    let value = match stored {
                        Some(ParamValue::Bool(v)) => *v,
                        _ => param.default_plain_value(),
                    };
                    gesture(setter, param, value);
                }
                TypedParam::Int(param) => {
                    let value = match stored {
                        Some(ParamValue::Int(v)) => *v,
                        _ => param.default_plain_value(),
                    };
                    gesture(setter, param, value);
                }
            }
        }
    }

    /// The contents of a `.sopreset` file.
    pub fn encode(&self) -> Vec<u8> {
        use proto::param_value::Value;

        let params = self
            .params
            .iter()
            .map(|(id, value)| {
                let value = Some(match *value {
                    ParamValue::Int(v) => Value::IntValue(v),
                    ParamValue::Float(v) => Value::FloatValue(v),
                    ParamValue::Bool(v) => Value::BoolValue(v),
                });
                (id.clone(), proto::ParamValue { value })
            })
            .collect();

        proto::Preset {
            version: self.version,
            name: self.name.clone(),
            description: self.description.clone(),
            param_count: Some(self.params.len() as u32),
            params,
        }
        .encode_to_vec()
    }

    /// Read the contents of a `.sopreset` file.
    pub fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        use proto::param_value::Value;

        let message = proto::Preset::decode(bytes)?;
        if message.param_count.map(|count| count as usize) != Some(message.params.len()) {
            anyhow::bail!("Incomplete preset file");
        }
        let params = message
            .params
            .into_iter()
            .filter_map(|(id, param)| {
                let value = match param.value? {
                    Value::IntValue(v) => ParamValue::Int(v),
                    Value::FloatValue(v) if v.is_finite() => ParamValue::Float(v),
                    Value::FloatValue(_) => return None,
                    Value::BoolValue(v) => ParamValue::Bool(v),
                };
                Some((id, value))
            })
            .collect();

        Self {
            version: message.version,
            name: message.name,
            description: message.description,
            params,
        }
        .validated()
    }

    /// Save preset to a `.sopreset` file.
    pub fn save_to_file(&self, path: &Path) -> anyhow::Result<()> {
        write_replacing(path, &self.encode())?;
        Ok(())
    }

    /// Load a `.sopreset` file, or a legacy `.json` preset.
    pub fn load_from_file(path: &Path) -> anyhow::Result<Self> {
        let bytes = fs::read(path)?;
        let legacy = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(LEGACY_PRESET_EXT));

        if legacy {
            serde_json::from_slice::<Self>(&bytes)?.validated()
        } else {
            Self::decode(&bytes)
        }
    }

    /// Checks shared by both formats.
    fn validated(self) -> anyhow::Result<Self> {
        // Every protobuf field is optional: without this an empty file would be a preset
        // that resets every parameter. A blank name would also leave no file name.
        if self.version == 0 || self.name.trim().is_empty() {
            anyhow::bail!("Not a preset file");
        }
        // For future migrations.
        if self.version > PRESET_VERSION {
            anyhow::bail!(
                "Preset version {} is newer than supported version {}",
                self.version,
                PRESET_VERSION
            );
        }
        Ok(self)
    }

    /// Sanitize a name for use as a filename.
    pub fn sanitize_filename(name: &str) -> String {
        name.chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
            .trim()
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::scratch_dir;
    use nice_plug::context::gui::{GuiContext, GuiContextInner};
    use nice_plug::context::PluginApi;
    use nice_plug::params::internals::ParamPtr;
    use nice_plug::params::InternalParamMut;
    use nice_plug::plugin::PluginState;
    use nice_plug::prelude::{BoolParam, FloatParam, Params};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn test_preset_roundtrip() {
        let params = Arc::new(SpectralOrgasmParams::default());
        let preset = Preset::from_params("Test Preset".to_string(), &params);

        let loaded = Preset::decode(&preset.encode()).unwrap();
        assert_eq!(loaded.name, "Test Preset");
        assert_eq!(loaded.version, PRESET_VERSION);
        assert_eq!(loaded.description, None);
        assert_eq!(loaded.params, preset.params);
    }

    #[test]
    fn decoding_rejects_what_is_not_a_supported_preset() {
        let mut newer = Preset::clean();
        newer.version = PRESET_VERSION + 1;
        let mut unnamed = Preset::clean();
        unnamed.name = "  ".to_string();

        for bytes in [
            Vec::new(),
            b"{\"version\": 1, \"name\": \"JSON\"}".to_vec(),
            newer.encode(),
            unnamed.encode(),
        ] {
            assert!(Preset::decode(&bytes).is_err(), "{bytes:?}");
        }
    }

    #[test]
    fn decoding_rejects_a_file_cut_short_anywhere() {
        let bytes = Preset::clean().encode();
        for length in 0..bytes.len() {
            assert!(
                Preset::decode(&bytes[..length]).is_err(),
                "the first {length} bytes were accepted"
            );
        }
        assert!(Preset::decode(&bytes).is_ok());
    }

    #[test]
    fn saving_over_a_preset_leaves_no_temporary_file() {
        let dir = scratch_dir("replace");
        let path = dir.join("Clean.sopreset");
        Preset::clean().save_to_file(&path).unwrap();
        Preset::clean().save_to_file(&path).unwrap();

        assert_eq!(fs::read(&path).unwrap(), Preset::clean().encode());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn decoding_drops_values_that_are_not_finite() {
        let mut preset = Preset::clean();
        preset
            .params
            .insert("low_freq".to_string(), ParamValue::Float(f32::NAN));

        let loaded = Preset::decode(&preset.encode()).unwrap();

        assert!(!loaded.params.contains_key("low_freq"));
        assert_eq!(loaded.params.len(), preset.params.len() - 1);
    }

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(Preset::sanitize_filename("Clean Name"), "Clean Name");
        assert_eq!(
            Preset::sanitize_filename("Name/With\\Slashes"),
            "Name_With_Slashes"
        );
        assert_eq!(
            Preset::sanitize_filename("Name:With*Bad?Chars"),
            "Name_With_Bad_Chars"
        );
        assert_eq!(Preset::sanitize_filename("  Trim  "), "Trim");
    }

    #[test]
    fn test_clean_preset_matches_factory_defaults() {
        let clean = Preset::clean();
        let reference =
            Preset::from_params("Reference".to_string(), &SpectralOrgasmParams::default());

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
                (Some(ParamValue::Int(got)), ParamValue::Int(want)) => {
                    assert_eq!(got, want, "int param `{id}` is not at its default");
                }
                _ => panic!("param `{id}` missing from the Clean preset"),
            }
        }
    }

    /// The fixture is a preset file written by the pre-hardening build. It must still load,
    /// carry every parameter, and survive conversion to .sopreset without changing a value.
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
        // the sound. Keys added after v1 (the solo/bypass flags and clip settings) are
        // simply absent and therefore stay at their defaults.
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
            assert!(
                !fixture.params.contains_key(id),
                "v1 fixture must not contain `{id}`"
            );
            assert_eq!(
                defaults.get(id),
                Some(&ParamValue::Bool(false)),
                "`{id}` must default to false for old presets"
            );
        }
        for (id, default) in [
            ("clip_soft", ParamValue::Bool(false)),
            ("clip_threshold", ParamValue::Float(0.0)),
            ("clip_knee", ParamValue::Float(0.0)),
            ("clip_ceiling", ParamValue::Float(0.0)),
        ] {
            assert!(
                !fixture.params.contains_key(id),
                "v1 fixture must not contain `{id}`"
            );
            assert_eq!(
                defaults.get(id),
                Some(&default),
                "`{id}` must default for old presets"
            );
        }
        for (id, default) in [
            ("env_time_scale", ParamValue::Float(1.0)),
            ("env_slow_scale", ParamValue::Float(1.0)),
            ("env_curve", ParamValue::Float(0.0)),
            ("stereo_mode", ParamValue::Int(0)),
            ("stereo_link", ParamValue::Float(0.0)),
            ("oversample", ParamValue::Int(0)),
        ] {
            assert!(
                !fixture.params.contains_key(id),
                "v1 fixture must not contain `{id}`"
            );
            assert_eq!(
                defaults.get(id),
                Some(&default),
                "`{id}` must default for old presets"
            );
        }

        let converted = Preset::decode(&fixture.encode()).unwrap();
        assert_eq!(converted.name, fixture.name);
        assert_eq!(converted.description, fixture.description);
        assert_eq!(
            converted.params, fixture.params,
            "preset must convert without changes"
        );
    }

    struct TestHost {
        begins: AtomicUsize,
        sets: AtomicUsize,
        ends: AtomicUsize,
    }

    impl TestHost {
        fn new() -> Self {
            Self {
                begins: AtomicUsize::new(0),
                sets: AtomicUsize::new(0),
                ends: AtomicUsize::new(0),
            }
        }
    }

    impl GuiContextInner for TestHost {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Standalone
        }

        unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {
            self.begins.fetch_add(1, Ordering::Relaxed);
        }

        unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
            self.sets.fetch_add(1, Ordering::Relaxed);
            unsafe {
                param._internal_set_normalized_value(normalized);
            }
        }

        unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {
            self.ends.fetch_add(1, Ordering::Relaxed);
        }

        fn get_state(&self) -> PluginState {
            PluginState {
                version: String::new(),
                params: BTreeMap::new(),
                fields: BTreeMap::new(),
            }
        }

        fn set_state(&self, _state: PluginState) {}
    }

    fn apply_preset(preset: &Preset, params: &SpectralOrgasmParams) -> (usize, usize, usize) {
        let host = Arc::new(TestHost::new());
        let gui = GuiContext::new(host.clone());
        let setter = gui.param_setter();
        preset.apply(params, &setter);
        (
            host.begins.load(Ordering::Relaxed),
            host.sets.load(Ordering::Relaxed),
            host.ends.load(Ordering::Relaxed),
        )
    }

    fn set_flag(params: &SpectralOrgasmParams, id: &str, value: bool) {
        let param: &BoolParam = match id {
            "low_solo" => &params.low_solo,
            "mid_solo" => &params.mid_solo,
            "high_solo" => &params.high_solo,
            "low_bypass" => &params.low_bypass,
            "mid_bypass" => &params.mid_bypass,
            "high_bypass" => &params.high_bypass,
            _ => panic!("unknown flag `{id}`"),
        };
        unsafe {
            let _ = param._internal_set_plain_value(value);
        }
    }

    fn get_flag(params: &SpectralOrgasmParams, id: &str) -> bool {
        let param: &BoolParam = match id {
            "low_solo" => &params.low_solo,
            "mid_solo" => &params.mid_solo,
            "high_solo" => &params.high_solo,
            "low_bypass" => &params.low_bypass,
            "mid_bypass" => &params.mid_bypass,
            "high_bypass" => &params.high_bypass,
            _ => panic!("unknown flag `{id}`"),
        };
        param.value()
    }

    fn set_float(param: &FloatParam, value: f32) {
        unsafe {
            let _ = param._internal_set_plain_value(value);
        }
    }

    fn set_int(param: &nice_plug::prelude::IntParam, value: i32) {
        unsafe {
            let _ = param._internal_set_plain_value(value);
        }
    }

    const ROUTING_FLAGS: [&str; 6] = [
        "low_solo",
        "mid_solo",
        "high_solo",
        "low_bypass",
        "mid_bypass",
        "high_bypass",
    ];

    fn assert_all_defaults(params: &SpectralOrgasmParams) {
        let defaults = SpectralOrgasmParams::default();
        let actual = params.param_map();
        let expected = defaults.param_map();
        assert_eq!(actual.len(), 60);
        for ((id, ptr, _), (default_id, default_ptr, _)) in actual.iter().zip(&expected) {
            assert_eq!(id, default_id);
            // SAFETY: the parameter structs outlive their pointers here.
            let (a, d) = unsafe {
                (
                    ptr.modulated_normalized_value(),
                    default_ptr.modulated_normalized_value(),
                )
            };
            assert!(
                (a - d).abs() < 1e-6,
                "`{id}` is not at its default: normalized {a} vs {d}"
            );
        }
    }

    fn normalized(params: &SpectralOrgasmParams, id: &str) -> f32 {
        let map = params.param_map();
        let (_, ptr, _) = map
            .iter()
            .find(|(name, _, _)| name == id)
            .unwrap_or_else(|| panic!("missing param `{id}`"));
        // SAFETY: the parameter struct outlives its pointer here.
        unsafe { ptr.modulated_normalized_value() }
    }

    #[test]
    fn applying_legacy_fixture_is_deterministic_p1() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clean-v1.json");
        let fixture_bytes = fs::read(&path).unwrap();
        let fixture = Preset::load_from_file(&path).unwrap();
        assert_eq!(fixture.params.len(), 41);

        // Each routing flag on its own, plus Web on, must be cleared by the old 41-key file.
        for id in ROUTING_FLAGS {
            let params = SpectralOrgasmParams::default();
            set_flag(&params, id, true);
            unsafe {
                let _ = params.web_mode._internal_set_plain_value(true);
            }

            let (begins, sets, ends) = apply_preset(&fixture, &params);
            assert_eq!(
                (begins, sets, ends),
                (60, 60, 60),
                "every parameter must get one balanced set gesture"
            );
            assert!(!get_flag(&params, id), "`{id}` survived the old preset");
            assert!(!params.web_mode.value(), "web_mode was not reset");
            assert_all_defaults(&params);
        }

        // A dirty session with non-default floats and clip settings is fully restored
        // by the old file, including the keys added after v1.
        let params = SpectralOrgasmParams::default();
        for id in ROUTING_FLAGS {
            set_flag(&params, id, true);
        }
        set_float(&params.low_freq, 320.0);
        set_float(&params.low_attack, 7.0);
        set_float(&params.input_gain, -12.0);
        set_float(&params.mix, 25.0);
        unsafe {
            let _ = params.clip_soft._internal_set_plain_value(true);
        }
        set_float(&params.clip_threshold, -6.0);
        set_float(&params.clip_knee, 6.0);
        set_float(&params.clip_ceiling, -3.0);
        set_int(&params.stereo_mode, 2);
        set_float(&params.stereo_link, 60.0);
        set_int(&params.oversample, 2);

        let _ = apply_preset(&fixture, &params);
        assert_all_defaults(&params);

        // Repeated loads and dirty-then-clean behave identically.
        let snapshot = params.param_map();
        let before: Vec<f32> = snapshot
            .iter()
            .map(|(_, ptr, _)| unsafe { ptr.modulated_normalized_value() })
            .collect();
        for id in ROUTING_FLAGS {
            set_flag(&params, id, true);
        }
        set_float(&params.high_freq, 9_000.0);
        unsafe {
            let _ = params.clip_soft._internal_set_plain_value(true);
        }
        set_float(&params.clip_knee, 12.0);
        let _ = apply_preset(&fixture, &params);
        let after: Vec<f32> = params
            .param_map()
            .iter()
            .map(|(_, ptr, _)| unsafe { ptr.modulated_normalized_value() })
            .collect();
        assert_eq!(before, after, "repeated legacy loads differed");
        assert_all_defaults(&params);

        assert_eq!(
            fs::read(&path).unwrap(),
            fixture_bytes,
            "the legacy fixture must never be modified"
        );
    }

    #[test]
    fn partial_preset_overlays_explicit_values_and_resets_omitted_keys() {
        let defaults = SpectralOrgasmParams::default();
        let mut preset = Preset::from_params("Partial".to_string(), &defaults);
        preset
            .params
            .insert("low_freq".to_string(), ParamValue::Float(300.0));
        preset
            .params
            .insert("web_mode".to_string(), ParamValue::Bool(true));
        preset
            .params
            .insert("low_solo".to_string(), ParamValue::Bool(true));
        preset.params.remove("high_freq");
        preset.params.remove("low_attack");
        preset.params.remove("delta");
        preset.params.remove("safety_clip");
        preset.params.remove("clip_soft");
        preset.params.remove("clip_knee");

        // Save and load through a scratch file.
        let dir = scratch_dir("partial_apply");
        let file = dir.join("Partial.sopreset");
        preset.save_to_file(&file).unwrap();
        let loaded = Preset::load_from_file(&file).unwrap();

        let params = SpectralOrgasmParams::default();
        set_float(&params.low_freq, 100.0);
        set_float(&params.high_freq, 9_000.0);
        set_float(&params.low_attack, 9.0);
        set_flag(&params, "low_solo", false);
        unsafe {
            let _ = params.delta._internal_set_plain_value(true);
            let _ = params.safety_clip._internal_set_plain_value(true);
            let _ = params.clip_soft._internal_set_plain_value(true);
        }
        set_float(&params.clip_knee, 12.0);
        set_float(&params.clip_ceiling, -12.0);

        let _ = apply_preset(&loaded, &params);
        assert!((normalized(&params, "low_freq") - normalized(&defaults, "low_freq")).abs() > 0.01);
        assert!((params.low_freq.value() - 300.0).abs() < 1e-3);
        assert!(params.web_mode.value());
        assert!(get_flag(&params, "low_solo"));
        assert!((params.high_freq.value() - 4000.0).abs() < 1e-3);
        assert!((params.low_attack.value() - 0.0).abs() < 1e-4);
        assert!(!params.delta.value());
        assert!(!params.safety_clip.value());
        assert!(!params.clip_soft.value());
        assert_eq!(params.clip_knee.value(), 0.0);
        assert_eq!(params.clip_ceiling.value(), 0.0);

        let _ = fs::remove_dir_all(&dir);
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

        let loaded = Preset::decode(&preset.encode()).unwrap();
        for id in ids {
            assert_eq!(
                loaded.params.get(id),
                Some(&ParamValue::Bool(true)),
                "`{id}` must survive a round-trip"
            );
        }
    }

    #[test]
    fn clip_settings_are_saved_and_round_trip() {
        let params = SpectralOrgasmParams::default();
        let mut preset = Preset::from_params("Clip".to_string(), &params);

        assert_eq!(
            preset.params.get("clip_soft"),
            Some(&ParamValue::Bool(false))
        );
        assert_eq!(
            preset.params.get("clip_threshold"),
            Some(&ParamValue::Float(0.0))
        );
        assert_eq!(
            preset.params.get("clip_knee"),
            Some(&ParamValue::Float(0.0))
        );
        assert_eq!(
            preset.params.get("clip_ceiling"),
            Some(&ParamValue::Float(0.0))
        );

        preset
            .params
            .insert("clip_soft".to_string(), ParamValue::Bool(true));
        preset
            .params
            .insert("clip_threshold".to_string(), ParamValue::Float(-6.0));
        preset
            .params
            .insert("clip_knee".to_string(), ParamValue::Float(6.0));
        preset
            .params
            .insert("clip_ceiling".to_string(), ParamValue::Float(-1.0));

        let loaded = Preset::decode(&preset.encode()).unwrap();

        let params = SpectralOrgasmParams::default();
        let _ = apply_preset(&loaded, &params);
        assert!(params.clip_soft.value());
        assert_eq!(params.clip_threshold.value(), -6.0);
        assert_eq!(params.clip_knee.value(), 6.0);
        assert_eq!(params.clip_ceiling.value(), -1.0);
    }

    #[test]
    fn env_shaping_settings_are_saved_and_round_trip() {
        let params = SpectralOrgasmParams::default();
        let mut preset = Preset::from_params("Envelope".to_string(), &params);

        assert_eq!(
            preset.params.get("env_time_scale"),
            Some(&ParamValue::Float(1.0))
        );
        assert_eq!(
            preset.params.get("env_slow_scale"),
            Some(&ParamValue::Float(1.0))
        );
        assert_eq!(
            preset.params.get("env_curve"),
            Some(&ParamValue::Float(0.0))
        );

        preset
            .params
            .insert("env_time_scale".to_string(), ParamValue::Float(0.5));
        preset
            .params
            .insert("env_slow_scale".to_string(), ParamValue::Float(2.0));
        preset
            .params
            .insert("env_curve".to_string(), ParamValue::Float(0.75));

        let loaded = Preset::decode(&preset.encode()).unwrap();

        let params = SpectralOrgasmParams::default();
        set_float(&params.env_time_scale, 1.5);
        set_float(&params.env_slow_scale, 1.5);
        set_float(&params.env_curve, 0.5);
        let _ = apply_preset(&loaded, &params);
        assert_eq!(params.env_time_scale.value(), 0.5);
        assert_eq!(params.env_slow_scale.value(), 2.0);
        assert_eq!(params.env_curve.value(), 0.75);

        // An old preset without the three keys restores their defaults.
        let mut legacy = Preset::from_params("Legacy".to_string(), &params);
        legacy.params.remove("env_time_scale");
        legacy.params.remove("env_slow_scale");
        legacy.params.remove("env_curve");
        let _ = apply_preset(&legacy, &params);
        assert_eq!(params.env_time_scale.value(), 1.0);
        assert_eq!(params.env_slow_scale.value(), 1.0);
        assert_eq!(params.env_curve.value(), 0.0);
    }

    #[test]
    fn stereo_settings_are_saved_and_round_trip() {
        let params = SpectralOrgasmParams::default();
        let mut preset = Preset::from_params("Stereo".to_string(), &params);

        assert_eq!(preset.params.get("stereo_mode"), Some(&ParamValue::Int(0)));
        assert_eq!(
            preset.params.get("stereo_link"),
            Some(&ParamValue::Float(0.0))
        );

        preset
            .params
            .insert("stereo_mode".to_string(), ParamValue::Int(2));
        preset
            .params
            .insert("stereo_link".to_string(), ParamValue::Float(75.0));

        let loaded = Preset::decode(&preset.encode()).unwrap();

        let params = SpectralOrgasmParams::default();
        set_int(&params.stereo_mode, 1);
        set_float(&params.stereo_link, 25.0);
        let _ = apply_preset(&loaded, &params);
        assert_eq!(params.stereo_mode.value(), 2);
        assert_eq!(params.stereo_link.value(), 75.0);

        // An old preset without the two keys restores their defaults.
        let mut legacy = Preset::from_params("Legacy".to_string(), &params);
        legacy.params.remove("stereo_mode");
        legacy.params.remove("stereo_link");
        let _ = apply_preset(&legacy, &params);
        assert_eq!(params.stereo_mode.value(), 0);
        assert_eq!(params.stereo_link.value(), 0.0);
    }

    #[test]
    fn oversample_setting_is_saved_and_round_trips() {
        let params = SpectralOrgasmParams::default();
        let mut preset = Preset::from_params("Oversample".to_string(), &params);
        assert_eq!(preset.params.get("oversample"), Some(&ParamValue::Int(0)));

        preset
            .params
            .insert("oversample".to_string(), ParamValue::Int(2));
        let loaded = Preset::decode(&preset.encode()).unwrap();

        let params = SpectralOrgasmParams::default();
        set_int(&params.oversample, 1);
        let _ = apply_preset(&loaded, &params);
        assert_eq!(params.oversample.value(), 2);

        // An old preset without the key restores the default (off).
        let mut legacy = Preset::from_params("Legacy".to_string(), &params);
        legacy.params.remove("oversample");
        let _ = apply_preset(&legacy, &params);
        assert_eq!(params.oversample.value(), 0);
    }

    #[test]
    fn test_clean_preset_roundtrips_through_a_file() {
        let dir = scratch_dir("clean_file");
        let path = dir.join("Clean.sopreset");
        Preset::clean().save_to_file(&path).unwrap();
        let loaded = Preset::load_from_file(&path).unwrap();

        assert_eq!(loaded.name, CLEAN_PRESET_NAME);
        assert_eq!(loaded.params.len(), Preset::clean().params.len());
        let _ = fs::remove_dir_all(&dir);
    }
}
