// src/presets/factory.rs
//
// Presets shipped with the plugin. A setting a file leaves out stays at its default. They
// are binary: to change one, load it in the plugin, save it and copy the saved file here.

use super::format::Preset;

/// The files written into the preset folder.
pub(crate) const FACTORY_PRESETS: [&[u8]; 9] = [
    include_bytes!("../../resources/presets/factory/Drum Punch.sopreset"),
    include_bytes!("../../resources/presets/factory/Tight and Dry.sopreset"),
    include_bytes!("../../resources/presets/factory/Room Bloom.sopreset"),
    include_bytes!("../../resources/presets/factory/Soft Touch.sopreset"),
    include_bytes!("../../resources/presets/factory/Kick Weight.sopreset"),
    include_bytes!("../../resources/presets/factory/Snare Crack.sopreset"),
    include_bytes!("../../resources/presets/factory/Slow Glue.sopreset"),
    include_bytes!("../../resources/presets/factory/Spider Web.sopreset"),
    include_bytes!("../../resources/presets/factory/Clipped Smash.sopreset"),
];

/// What earlier versions shipped under the same names. A file that still holds one of these
/// was never edited, so it is brought up to date.
pub(crate) const PREVIOUS_FACTORY_PRESETS: [&[u8]; 13] = [
    include_bytes!("../../resources/presets/factory/previous/Drum Punch.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Tight and Dry.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Room Bloom.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Soft Touch.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Kick Weight.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Snare Crack.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Slow Glue.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Spider Web.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Clipped Smash.sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Drum Punch (first Pump).sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Snare Crack (first Pump).sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Spider Web (first Pump).sopreset"),
    include_bytes!("../../resources/presets/factory/previous/Tight and Dry (first Pump).sopreset"),
];

/// The shipped presets, parsed.
pub fn factory_presets() -> Vec<Preset> {
    FACTORY_PRESETS
        .iter()
        .filter_map(|bytes| Preset::decode(bytes).ok())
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
