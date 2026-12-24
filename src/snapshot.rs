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
