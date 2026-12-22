//! User preferences that outlive a plugin instance.
//!
//! Currently only the GUI scale, stored next to the preset library in the platform data
//! directory. This mirrors Serum's "set as default" behaviour: the value belongs to the
//! plugin installation, not to the DAW project or the host's plugin state.
//!
//! All I/O here runs on the GUI/main thread. Nothing in this module is touched from
//! `process()`.

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

/// Lowest GUI scale offered by the editor.
pub const MIN_UI_SCALE: f32 = 0.5;
/// Highest GUI scale offered by the editor.
pub const MAX_UI_SCALE: f32 = 2.0;

/// Fixed scale steps shown in the title menu (50 % … 200 %).
pub const UI_SCALE_STEPS: [f32; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

const SETTINGS_FILE: &str = "ui.json";

/// Persisted GUI preferences.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UiSettings {
    /// GUI scale factor, `1.0` = 100 %.
    pub scale: f32,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self { scale: 1.0 }
    }
}

impl UiSettings {
    /// Clamp a scale factor into the supported range, falling back to 100 % for
    /// non-finite values (corrupt file, NaN from a drag calculation).
    pub fn clamp_scale(scale: f32) -> f32 {
        if scale.is_finite() {
            scale.clamp(MIN_UI_SCALE, MAX_UI_SCALE)
        } else {
            1.0
        }
    }

    pub fn with_scale(scale: f32) -> Self {
        Self {
            scale: Self::clamp_scale(scale),
        }
    }

    /// `<platform data dir>/ui.json`.
    pub fn default_path() -> Option<PathBuf> {
        ProjectDirs::from("com", "Wyz3Music", "Spectral Orgasm")
            .map(|dirs| dirs.data_dir().join(SETTINGS_FILE))
    }

    /// Best-effort load: a missing or malformed file falls back to 100 %.
    pub fn load() -> Self {
        Self::default_path()
            .as_deref()
            .and_then(|path| Self::load_from(path).ok())
            .unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> anyhow::Result<Self> {
        let json = fs::read_to_string(path)?;
        let settings: Self = serde_json::from_str(&json)?;
        Ok(Self::with_scale(settings.scale))
    }

    /// Best-effort save, matching the preset manager's policy: a read-only data
    /// directory must not break the editor.
    pub fn save(&self) {
        let Some(path) = Self::default_path() else {
            return;
        };
        let _ = self.save_to(&path);
    }

    pub fn save_to(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A unique scratch directory per test, so parallel test threads never collide.
    fn scratch_dir(tag: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "spectral_orgasm_ui_settings_{}_{}_{}",
            tag,
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_round_trip() {
        let dir = scratch_dir("roundtrip");
        let path = dir.join(SETTINGS_FILE);

        // `save_to` is nested, so the parent must be created here.
        let settings = UiSettings::with_scale(1.5);
        settings.save_to(&path).unwrap();

        let loaded = UiSettings::load_from(&path).unwrap();
        assert_eq!(loaded, settings);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_missing_file_uses_default() {
        let dir = scratch_dir("missing");
        let path = dir.join("does-not-exist.json");

        assert!(UiSettings::load_from(&path).is_err());
        assert_eq!(UiSettings::default().scale, 1.0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_malformed_file_is_rejected() {
        let dir = scratch_dir("malformed");
        let path = dir.join(SETTINGS_FILE);
        fs::write(&path, "not json").unwrap();

        assert!(UiSettings::load_from(&path).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_scale_is_clamped() {
        assert_eq!(UiSettings::with_scale(0.1).scale, MIN_UI_SCALE);
        assert_eq!(UiSettings::with_scale(0.5).scale, 0.5);
        assert_eq!(UiSettings::with_scale(9.0).scale, MAX_UI_SCALE);
        assert_eq!(UiSettings::with_scale(f32::NAN).scale, 1.0);
        assert_eq!(UiSettings::with_scale(f32::INFINITY).scale, 1.0);
    }

    #[test]
    fn test_out_of_range_file_value_is_clamped() {
        let dir = scratch_dir("clamped");
        let path = dir.join(SETTINGS_FILE);
        fs::write(&path, r#"{"scale": 42.0}"#).unwrap();

        assert_eq!(UiSettings::load_from(&path).unwrap().scale, MAX_UI_SCALE);

        let _ = fs::remove_dir_all(&dir);
    }
}
