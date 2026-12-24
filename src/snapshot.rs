// src/snapshot.rs
//
// The block snapshot: the parameters as the DSP sees them for one audio block.

use crate::dsp::chain::{BandValues, ClipParams, CombParams, ProcessingValues};
use crate::params::{gain_db_to_linear, SpectralOrgasmParams};

/// Reads every parameter once and converts it to the units the DSP uses.
///
/// Safe on the audio thread: no allocation, lock, I/O or panic path. Call once per block and
/// use the same result for `prepare_block` and every sample. Values are not smoothed.
/// `bands`, `solo` and `bypass` are in low, mid, high order.
pub(crate) fn read(params: &SpectralOrgasmParams) -> ProcessingValues {
    ProcessingValues {
        input_gain: gain_db_to_linear(params.input_gain.value()),
        output_gain: gain_db_to_linear(params.output_gain.value()),
        mix: params.mix.value() / 100.0,
        bands: [
            BandValues {
                attack: params.low_attack.value(),
                sustain: params.low_sustain.value(),
                gain: 10.0_f32.powf(params.low_gain.value() / 20.0),
                fast_attack_mult: params.low_fast_attack_mult.value(),
                fast_release_mult: params.low_fast_release_mult.value(),
                slow_attack_mult: params.low_slow_attack_mult.value(),
                slow_release_mult: params.low_slow_release_mult.value(),
                comb: CombParams {
                    delay_ms: params.web_low_delay.value(),
                    feedback: params.web_low_feedback.value(),
                    mix: params.web_low_mix.value() / 100.0,
                },
            },
            BandValues {
                attack: params.mid_attack.value(),
                sustain: params.mid_sustain.value(),
                gain: 10.0_f32.powf(params.mid_gain.value() / 20.0),
                fast_attack_mult: params.mid_fast_attack_mult.value(),
                fast_release_mult: params.mid_fast_release_mult.value(),
                slow_attack_mult: params.mid_slow_attack_mult.value(),
                slow_release_mult: params.mid_slow_release_mult.value(),
                comb: CombParams {
                    delay_ms: params.web_mid_delay.value(),
                    feedback: params.web_mid_feedback.value(),
                    mix: params.web_mid_mix.value() / 100.0,
                },
            },
            BandValues {
                attack: params.high_attack.value(),
                sustain: params.high_sustain.value(),
                gain: 10.0_f32.powf(params.high_gain.value() / 20.0),
                fast_attack_mult: params.high_fast_attack_mult.value(),
                fast_release_mult: params.high_fast_release_mult.value(),
                slow_attack_mult: params.high_slow_attack_mult.value(),
                slow_release_mult: params.high_slow_release_mult.value(),
                comb: CombParams {
                    delay_ms: params.web_high_delay.value(),
                    feedback: params.web_high_feedback.value(),
                    mix: params.web_high_mix.value() / 100.0,
                },
            },
        ],
        low_freq: params.low_freq.value(),
        high_freq: params.high_freq.value(),
        env_attack_ms: params.attack_time.value(),
        env_release_ms: params.release_time.value(),
        env_time_scale: params.env_time_scale.value(),
        env_slow_scale: params.env_slow_scale.value(),
        env_curve: params.env_curve.value(),
        stereo_mode: params.stereo_mode.value().clamp(0, 2) as u8,
        stereo_link: params.stereo_link.value() / 100.0,
        oversample: params.oversample.value().clamp(0, 2) as u8,
        web_mode: params.web_mode.value(),
        delta: params.delta.value(),
        safety_clip: params.safety_clip.value(),
        dc_blocker: params.dc_blocker.value(),
        clip: ClipParams::from_db(
            params.clip_soft.value(),
            params.clip_threshold.value(),
            params.clip_knee.value(),
            params.clip_ceiling.value(),
        ),
        solo: [
            params.low_solo.value(),
            params.mid_solo.value(),
            params.high_solo.value(),
        ],
        bypass: [
            params.low_bypass.value(),
            params.mid_bypass.value(),
            params.high_bypass.value(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use nice_plug::prelude::*;

    use super::*;

    /// Settings under which each clip parameter moves its own part of the clip curve.
    const BASE: [(&str, f32); 4] = [
        ("clip_soft", 1.0),
        ("clip_threshold", -12.0),
        ("clip_knee", 6.0),
        ("clip_ceiling", -3.0),
    ];

    /// For every parameter: a value different from `BASE`, and the fields it must change.
    const WIRING: [(&str, f32, &[&str]); 57] = [
        ("input_gain", -6.0, &["input_gain"]),
        ("output_gain", -6.0, &["output_gain"]),
        ("mix", 25.0, &["mix"]),
        ("low_attack", 6.0, &["low.attack"]),
        ("low_sustain", 6.0, &["low.sustain"]),
        ("low_gain", 6.0, &["low.gain"]),
        ("low_fast_attack_mult", 2.0, &["low.fast_attack_mult"]),
        ("low_fast_release_mult", 2.0, &["low.fast_release_mult"]),
        ("low_slow_attack_mult", 2.0, &["low.slow_attack_mult"]),
        ("low_slow_release_mult", 2.0, &["low.slow_release_mult"]),
        ("web_low_delay", 10.0, &["low.comb.delay_ms"]),
        ("web_low_feedback", 0.2, &["low.comb.feedback"]),
        ("web_low_mix", 80.0, &["low.comb.mix"]),
        ("mid_attack", 6.0, &["mid.attack"]),
        ("mid_sustain", 6.0, &["mid.sustain"]),
        ("mid_gain", 6.0, &["mid.gain"]),
        ("mid_fast_attack_mult", 2.0, &["mid.fast_attack_mult"]),
        ("mid_fast_release_mult", 2.0, &["mid.fast_release_mult"]),
        ("mid_slow_attack_mult", 2.0, &["mid.slow_attack_mult"]),
        ("mid_slow_release_mult", 2.0, &["mid.slow_release_mult"]),
        ("web_mid_delay", 10.0, &["mid.comb.delay_ms"]),
        ("web_mid_feedback", 0.2, &["mid.comb.feedback"]),
        ("web_mid_mix", 80.0, &["mid.comb.mix"]),
        ("high_attack", 6.0, &["high.attack"]),
        ("high_sustain", 6.0, &["high.sustain"]),
        ("high_gain", 6.0, &["high.gain"]),
        ("high_fast_attack_mult", 2.0, &["high.fast_attack_mult"]),
        ("high_fast_release_mult", 2.0, &["high.fast_release_mult"]),
        ("high_slow_attack_mult", 2.0, &["high.slow_attack_mult"]),
        ("high_slow_release_mult", 2.0, &["high.slow_release_mult"]),
        ("web_high_delay", 10.0, &["high.comb.delay_ms"]),
        ("web_high_feedback", 0.2, &["high.comb.feedback"]),
        ("web_high_mix", 80.0, &["high.comb.mix"]),
        ("low_freq", 120.0, &["low_freq"]),
        ("high_freq", 8000.0, &["high_freq"]),
        ("attack_time", 20.0, &["env_attack_ms"]),
        ("release_time", 200.0, &["env_release_ms"]),
        ("env_time_scale", 2.0, &["env_time_scale"]),
        ("env_slow_scale", 2.0, &["env_slow_scale"]),
        ("env_curve", 0.5, &["env_curve"]),
        ("stereo_mode", 2.0, &["stereo_mode"]),
        ("stereo_link", 40.0, &["stereo_link"]),
        ("oversample", 1.0, &["oversample"]),
        ("web_mode", 1.0, &["web_mode"]),
        ("delta", 1.0, &["delta"]),
        ("safety_clip", 1.0, &["safety_clip"]),
        ("dc_blocker", 1.0, &["dc_blocker"]),
        ("clip_soft", 0.0, &["clip.soft"]),
        ("clip_threshold", -18.0, &["clip.lo", "clip.hard"]),
        ("clip_knee", 9.0, &["clip.lo"]),
        ("clip_ceiling", -6.0, &["clip.ceiling"]),
        ("low_solo", 1.0, &["low.solo"]),
        ("mid_solo", 1.0, &["mid.solo"]),
        ("high_solo", 1.0, &["high.solo"]),
        ("low_bypass", 1.0, &["low.bypass"]),
        ("mid_bypass", 1.0, &["mid.bypass"]),
        ("high_bypass", 1.0, &["high.bypass"]),
    ];

    fn set(params: &SpectralOrgasmParams, id: &str, plain: f32) {
        let (_, ptr, _) = params
            .param_map()
            .into_iter()
            .find(|(name, _, _)| name == id)
            .unwrap_or_else(|| panic!("unknown parameter {id}"));
        // SAFETY: the pointer refers to `params`, which outlives these calls and is not shared.
        unsafe {
            ptr._internal_set_normalized_value(ptr.preview_normalized(plain));
        }
    }

    /// Every snapshot field by name. No `..` in the patterns, so a new DSP field does not
    /// compile until it is listed here.
    fn fields(values: &ProcessingValues) -> BTreeMap<String, u32> {
        let ProcessingValues {
            input_gain,
            output_gain,
            mix,
            bands,
            low_freq,
            high_freq,
            env_attack_ms,
            env_release_ms,
            env_time_scale,
            env_slow_scale,
            env_curve,
            stereo_mode,
            stereo_link,
            oversample,
            web_mode,
            delta,
            safety_clip,
            dc_blocker,
            clip,
            solo,
            bypass,
        } = *values;
        let ClipParams {
            soft,
            lo,
            ceiling,
            hard,
        } = clip;

        let mut out = BTreeMap::new();
        for (name, value) in [
            ("input_gain", input_gain),
            ("output_gain", output_gain),
            ("mix", mix),
            ("low_freq", low_freq),
            ("high_freq", high_freq),
            ("env_attack_ms", env_attack_ms),
            ("env_release_ms", env_release_ms),
            ("env_time_scale", env_time_scale),
            ("env_slow_scale", env_slow_scale),
            ("env_curve", env_curve),
            ("stereo_link", stereo_link),
            ("clip.lo", lo),
            ("clip.ceiling", ceiling),
            ("clip.hard", hard),
        ] {
            out.insert(name.to_owned(), value.to_bits());
        }
        for (name, value) in [
            ("stereo_mode", u32::from(stereo_mode)),
            ("oversample", u32::from(oversample)),
            ("web_mode", u32::from(web_mode)),
            ("delta", u32::from(delta)),
            ("safety_clip", u32::from(safety_clip)),
            ("dc_blocker", u32::from(dc_blocker)),
            ("clip.soft", u32::from(soft)),
        ] {
            out.insert(name.to_owned(), value);
        }
        for (index, band_name) in ["low", "mid", "high"].into_iter().enumerate() {
            let BandValues {
                attack,
                sustain,
                gain,
                fast_attack_mult,
                fast_release_mult,
                slow_attack_mult,
                slow_release_mult,
                comb,
            } = bands[index];
            let CombParams {
                delay_ms,
                feedback,
                mix,
            } = comb;
            for (name, value) in [
                ("attack", attack),
                ("sustain", sustain),
                ("gain", gain),
                ("fast_attack_mult", fast_attack_mult),
                ("fast_release_mult", fast_release_mult),
                ("slow_attack_mult", slow_attack_mult),
                ("slow_release_mult", slow_release_mult),
                ("comb.delay_ms", delay_ms),
                ("comb.feedback", feedback),
                ("comb.mix", mix),
            ] {
                out.insert(format!("{band_name}.{name}"), value.to_bits());
            }
            out.insert(format!("{band_name}.solo"), u32::from(solo[index]));
            out.insert(format!("{band_name}.bypass"), u32::from(bypass[index]));
        }
        out
    }

    #[test]
    fn default_parameters_give_the_default_snapshot() {
        let band = |delay_ms: f32| BandValues {
            attack: 0.0,
            sustain: 0.0,
            gain: 1.0,
            fast_attack_mult: 1.0,
            fast_release_mult: 1.0,
            slow_attack_mult: 4.0,
            slow_release_mult: 4.0,
            comb: CombParams {
                delay_ms,
                feedback: 0.5,
                mix: 0.5,
            },
        };
        let expected = ProcessingValues {
            input_gain: 1.0,
            output_gain: 1.0,
            mix: 1.0,
            bands: [band(5.0), band(3.0), band(1.5)],
            low_freq: 200.0,
            high_freq: 4000.0,
            env_attack_ms: 5.0,
            env_release_ms: 50.0,
            env_time_scale: 1.0,
            env_slow_scale: 1.0,
            env_curve: 0.0,
            stereo_mode: 0,
            stereo_link: 0.0,
            oversample: 0,
            web_mode: false,
            delta: false,
            safety_clip: false,
            dc_blocker: false,
            clip: ClipParams::default(),
            solo: [false; 3],
            bypass: [false; 3],
        };

        assert_eq!(
            fields(&read(&SpectralOrgasmParams::default())),
            fields(&expected)
        );
    }

    #[test]
    fn each_parameter_changes_only_its_own_fields() {
        let mut ids: Vec<String> = SpectralOrgasmParams::default()
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        let mut listed: Vec<String> = WIRING.iter().map(|(id, _, _)| (*id).to_owned()).collect();
        ids.sort();
        listed.sort();
        assert_eq!(ids, listed, "WIRING must list every parameter once");

        for (id, plain, expected) in WIRING {
            let params = SpectralOrgasmParams::default();
            for (base_id, value) in BASE {
                set(&params, base_id, value);
            }
            let before = fields(&read(&params));
            set(&params, id, plain);
            let after = fields(&read(&params));

            let mut changed: Vec<&str> = before
                .iter()
                .filter(|(name, value)| after[*name] != **value)
                .map(|(name, _)| name.as_str())
                .collect();
            let mut expected = expected.to_vec();
            changed.sort_unstable();
            expected.sort_unstable();
            assert_eq!(changed, expected, "parameter {id}");
        }
    }

    #[test]
    fn values_are_converted_to_dsp_units() {
        let params = SpectralOrgasmParams::default();
        for (id, plain) in [
            ("input_gain", -24.0),
            ("output_gain", -6.0),
            ("low_gain", -24.0),
            ("mix", 25.0),
            ("web_mid_mix", 80.0),
            ("stereo_link", 40.0),
            ("clip_soft", 1.0),
            ("clip_threshold", -12.0),
            ("clip_knee", 6.0),
            ("clip_ceiling", -3.0),
        ] {
            set(&params, id, plain);
        }
        let values = read(&params);
        let linear = |db: f32| 10.0_f32.powf(db / 20.0);
        let close = |a: f32, b: f32| assert!((a - b).abs() < 1.0e-6, "{a} != {b}");

        // The range minimum is true silence for input/output gain but not for band gains.
        assert_eq!(values.input_gain, 0.0);
        close(values.bands[0].gain, linear(-24.0));
        close(values.output_gain, linear(-6.0));
        close(values.mix, 0.25);
        close(values.bands[1].comb.mix, 0.8);
        close(values.stereo_link, 0.4);
        assert!(values.clip.soft);
        close(values.clip.lo, linear(-18.0));
        close(values.clip.hard, linear(-12.0));
        close(values.clip.ceiling, linear(-3.0));
    }
}
