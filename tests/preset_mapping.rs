//! Pins how presets map to parameters: the saved contents, and the exact order and values of
//! the changes sent to the host when a preset loads.
//!
//! Reference files are in `tests/fixtures/preset_mapping/`. A new parameter changes them;
//! regenerate only deliberately with
//! `cargo test --test preset_mapping -- --ignored regenerate_preset_mapping_fixtures`.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::context::PluginApi;
use nice_plug::params::internals::ParamPtr;
use nice_plug::plugin::PluginState;
use nice_plug::prelude::Params;
use spectral_orgasm::params::SpectralOrgasmParams;
use spectral_orgasm::presets::Preset;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn read_fixture(name: &str) -> Vec<u8> {
    let path = fixtures().join("preset_mapping").join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Checkouts may convert line endings in the gesture logs; they are written with `\n`.
fn read_log(name: &str) -> String {
    String::from_utf8(read_fixture(name))
        .expect("gesture log is UTF-8")
        .replace("\r\n", "\n")
}

/// The bytes `save_to_file` writes.
fn saved(preset: &Preset, tag: &str) -> Vec<u8> {
    let path = std::env::temp_dir().join(format!(
        "spectral_orgasm_preset_mapping_{tag}_{}.sopreset",
        std::process::id()
    ));
    preset.save_to_file(&path).expect("save preset");
    let bytes = fs::read(&path).expect("read saved preset");
    let _ = fs::remove_file(&path);
    bytes
}

/// Every parameter moved away from its default. Floats all get different values, so a
/// value written under the wrong key shows up.
fn all_changed() -> SpectralOrgasmParams {
    let params = SpectralOrgasmParams::default();
    for (index, (id, ptr, _)) in params.param_map().into_iter().enumerate() {
        // SAFETY: the pointers refer to `params`, which is alive and not shared.
        unsafe {
            let from = ptr.modulated_normalized_value();
            let to = match ptr {
                ParamPtr::BoolParam(_) => 1.0 - from,
                ParamPtr::IntParam(_) => 1.0,
                _ => 0.03 + 0.94 * ((index * 37 % 101) as f32 / 101.0),
            };
            ptr._internal_set_normalized_value(to);
            assert_ne!(ptr.modulated_normalized_value(), from, "{id} did not move");
        }
    }
    params
}

/// Default parameters with only `id` moved away from its default.
fn only_changed(id: &str) -> SpectralOrgasmParams {
    let params = SpectralOrgasmParams::default();
    let changed = all_changed();
    let value_in = |source: &SpectralOrgasmParams| {
        let (_, ptr, _) = source
            .param_map()
            .into_iter()
            .find(|(name, ..)| name == id)
            .expect("known parameter");
        ptr
    };
    // SAFETY: both pointers refer to parameter sets that are alive and not shared.
    unsafe {
        value_in(&params)
            ._internal_set_normalized_value(value_in(&changed).modulated_normalized_value());
    }
    params
}

fn parameter_ids() -> Vec<String> {
    let params = SpectralOrgasmParams::default();
    params.param_map().into_iter().map(|(id, ..)| id).collect()
}

struct RecordingHost {
    ids: Vec<(ParamPtr, String)>,
    log: Mutex<String>,
}

impl RecordingHost {
    fn record(&self, event: &str, param: ParamPtr, value: Option<f32>) {
        let id = &self
            .ids
            .iter()
            .find(|(ptr, _)| *ptr == param)
            .expect("gesture for an unknown parameter")
            .1;
        let value = value.map(|v| format!(" {v:?}")).unwrap_or_default();
        self.log
            .lock()
            .unwrap()
            .push_str(&format!("{event} {id}{value}\n"));
    }
}

impl GuiContextInner for RecordingHost {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }

    unsafe fn raw_begin_set_parameter(&self, param: ParamPtr) {
        self.record("begin", param, None);
    }

    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        self.record("set", param, Some(normalized));
        unsafe {
            param._internal_set_normalized_value(normalized);
        }
    }

    unsafe fn raw_end_set_parameter(&self, param: ParamPtr) {
        self.record("end", param, None);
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

fn load_log(preset: &Preset, params: &SpectralOrgasmParams) -> String {
    let host = Arc::new(RecordingHost {
        ids: params
            .param_map()
            .into_iter()
            .map(|(id, ptr, _)| (ptr, id))
            .collect(),
        log: Mutex::new(String::new()),
    });
    let gui = GuiContext::new(host.clone());
    preset.apply(params, &gui.param_setter());
    let log = host.log.lock().unwrap().clone();
    log
}

/// Saved files, by reference file name.
fn save_cases() -> [(&'static str, Vec<u8>); 3] {
    let defaults = SpectralOrgasmParams::default();
    [
        (
            "defaults.sopreset",
            saved(
                &Preset::from_params("Defaults".to_string(), &defaults),
                "defaults",
            ),
        ),
        ("clean.sopreset", saved(&Preset::clean(), "clean")),
        (
            "all_changed.sopreset",
            saved(
                &Preset::from_params("All changed".to_string(), &all_changed()),
                "all_changed",
            ),
        ),
    ]
}

/// Gesture logs, by reference file name.
fn load_cases() -> [(&'static str, String); 3] {
    let load = |file: PathBuf| Preset::load_from_file(&file).expect("load preset fixture");
    let ours = |name: &str| load(fixtures().join("preset_mapping").join(name));
    [
        (
            "load_all_changed.gestures",
            load_log(
                &ours("all_changed.sopreset"),
                &SpectralOrgasmParams::default(),
            ),
        ),
        (
            "load_legacy.gestures",
            load_log(&load(fixtures().join("clean-v1.json")), &all_changed()),
        ),
        (
            // Wrong types, a whole-number float and an unknown key.
            "load_odd.gestures",
            load_log(&ours("odd.sopreset"), &all_changed()),
        ),
    ]
}

/// Compared decoded, because protobuf does not promise the same bytes across library versions:
/// <https://protobuf.dev/programming-guides/serialization-not-canonical/>.
#[test]
fn saved_presets_match_reference() {
    let dir = fixtures().join("preset_mapping");
    for (name, bytes) in save_cases() {
        let actual = Preset::decode(&bytes).expect("decode saved preset");
        let expected = Preset::load_from_file(&dir.join(name)).expect("load preset fixture");
        assert_eq!(actual.version, expected.version, "{name}");
        assert_eq!(actual.name, expected.name, "{name}");
        assert_eq!(actual.description, expected.description, "{name}");
        assert_eq!(actual.params, expected.params, "{name}");
    }
}

#[test]
fn saved_keys_are_the_parameter_ids() {
    let params = SpectralOrgasmParams::default();
    let mut ids: Vec<String> = params.param_map().into_iter().map(|(id, ..)| id).collect();
    ids.sort();
    let keys: Vec<String> = Preset::from_params("Keys".to_string(), &params)
        .params
        .into_keys()
        .collect();
    assert_eq!(keys, ids);
}

#[test]
fn loading_sends_the_reference_gestures() {
    for (name, actual) in load_cases() {
        let expected = read_log(name);
        let first_difference = actual
            .lines()
            .zip(expected.lines())
            .position(|(a, b)| a != b);
        assert!(
            actual == expected,
            "{name}: first difference at line {first_difference:?}"
        );
    }
}

#[test]
fn each_parameter_is_saved_under_its_own_key() {
    let defaults = Preset::from_params("p".to_string(), &SpectralOrgasmParams::default()).params;
    for id in parameter_ids() {
        let preset = Preset::from_params("p".to_string(), &only_changed(&id));
        let differing: Vec<&String> = defaults
            .keys()
            .filter(|key| preset.params.get(*key) != defaults.get(*key))
            .collect();
        assert_eq!(differing, [&id], "saving after changing {id}");
    }
}

#[test]
fn each_key_is_loaded_into_its_own_parameter() {
    let default_params = SpectralOrgasmParams::default();
    let defaults = default_params.param_map();
    for id in parameter_ids() {
        let preset = Preset::from_params("p".to_string(), &only_changed(&id));
        let target = SpectralOrgasmParams::default();
        load_log(&preset, &target);
        let moved: Vec<String> = target
            .param_map()
            .into_iter()
            .zip(&defaults)
            // SAFETY: both parameter sets are alive here.
            .filter(|((_, ptr, _), (_, default, _))| unsafe {
                (ptr.modulated_normalized_value() - default.modulated_normalized_value()).abs()
                    > 1.0e-6
            })
            .map(|((name, ..), _)| name)
            .collect();
        assert_eq!(
            moved,
            std::slice::from_ref(&id),
            "loading a preset that changes {id}"
        );
    }
}

#[test]
#[ignore = "developer utility: regenerates tests/fixtures/preset_mapping"]
fn regenerate_preset_mapping_fixtures() {
    let dir = fixtures().join("preset_mapping");
    fs::create_dir_all(&dir).expect("create fixture directory");
    for (name, text) in save_cases() {
        fs::write(dir.join(name), text).expect("write fixture");
    }
    for (name, text) in load_cases() {
        fs::write(dir.join(name), text).expect("write fixture");
    }
}
