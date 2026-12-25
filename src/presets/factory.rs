// src/presets/factory.rs
//
// Presets shipped with the plugin. Each file lists only the settings it changes.

use super::format::Preset;

/// The JSON written into the preset folder.
pub(crate) const FACTORY_PRESETS: [&str; 9] = [
    include_str!("factory/Drum Punch.json"),
    include_str!("factory/Tight and Dry.json"),
    include_str!("factory/Room Bloom.json"),
    include_str!("factory/Soft Touch.json"),
    include_str!("factory/Kick Weight.json"),
    include_str!("factory/Snare Crack.json"),
    include_str!("factory/Slow Glue.json"),
    include_str!("factory/Spider Web.json"),
    include_str!("factory/Clipped Smash.json"),
];

/// What earlier versions shipped under the same names. A file that still holds one of these
/// was never edited, so it is brought up to date.
pub(crate) const PREVIOUS_FACTORY_PRESETS: [&str; 13] = [
    include_str!("factory/previous/Drum Punch.json"),
    include_str!("factory/previous/Tight and Dry.json"),
    include_str!("factory/previous/Room Bloom.json"),
    include_str!("factory/previous/Soft Touch.json"),
    include_str!("factory/previous/Kick Weight.json"),
    include_str!("factory/previous/Snare Crack.json"),
    include_str!("factory/previous/Slow Glue.json"),
    include_str!("factory/previous/Spider Web.json"),
    include_str!("factory/previous/Clipped Smash.json"),
    include_str!("factory/previous/Drum Punch (first Pump).json"),
    include_str!("factory/previous/Snare Crack (first Pump).json"),
    include_str!("factory/previous/Spider Web (first Pump).json"),
    include_str!("factory/previous/Tight and Dry (first Pump).json"),
];

/// The shipped presets, parsed.
pub fn factory_presets() -> Vec<Preset> {
    FACTORY_PRESETS
        .iter()
        .filter_map(|json| serde_json::from_str(json).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use nice_plug::prelude::Params;

    use super::*;
    use crate::params::SpectralOrgasmParams;
    use crate::presets::ParamValue;

    /// Loading silently ignores unknown keys and clamps out-of-range values, so a typo
    /// in a shipped preset would go unnoticed without this.
    #[test]
    fn every_setting_is_a_known_parameter_within_its_range() {
        let presets = factory_presets();
        assert_eq!(
            presets.len(),
            FACTORY_PRESETS.len(),
            "a preset did not parse"
        );

        let params = SpectralOrgasmParams::default();
        let map = params.param_map();
        for preset in presets {
            for (id, value) in &preset.params {
                let (_, ptr, _) = map
                    .iter()
                    .find(|(name, ..)| name == id)
                    .unwrap_or_else(|| panic!("{}: unknown setting {id}", preset.name));
                let plain = match value {
                    ParamValue::Float(v) => *v,
                    ParamValue::Int(v) => *v as f32,
                    ParamValue::Bool(v) => f32::from(u8::from(*v)),
                };
                // SAFETY: `params` owns the values behind these pointers and outlives them.
                let restored = unsafe { ptr.preview_plain(ptr.preview_normalized(plain)) };
                assert!(
                    (restored - plain).abs() < 0.01,
                    "{}: {id} = {plain} is out of range",
                    preset.name
                );
            }
        }
    }
}
