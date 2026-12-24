// src/presets/mod.rs
//
// Preset management for Spectral Orgasm.
//
// `format` owns the JSON preset format (values, serialization, parameter mapping);
// `manager` owns the on-disk preset directory, listing, import/export and the
// thread-safe wrapper used by the editor.

mod factory;
mod format;
mod manager;

pub use factory::factory_presets;
pub use format::{ParamValue, Preset, CLEAN_PRESET_NAME};
pub use manager::{PresetInfo, PresetManager, SharedPresetManager};

/// A unique scratch directory per test, so parallel test threads never collide.
#[cfg(test)]
pub(crate) fn scratch_dir(tag: &str) -> std::path::PathBuf {
    use std::fs;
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
