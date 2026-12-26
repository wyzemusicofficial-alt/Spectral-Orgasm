// src/presets/mod.rs
//
// Preset management for Spectral Orgasm.
//
// `format` owns the `.sopreset` preset format (values, serialization, parameter mapping);
// `library` owns the preset directory, the list and the selection.

mod factory;
mod format;
mod library;

pub use factory::factory_presets;
pub use format::{ParamValue, Preset, CLEAN_PRESET_NAME};
pub(crate) use library::{PresetEntry, PresetLibrary};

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
