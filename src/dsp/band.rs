//! Per-band parameter snapshot and per-channel DSP state.
//!
//! One [`BandValues`] entry describes a band for a whole block; one [`BandState`]
//! owns that band's `TransientProcessor` and `CombFilter` on a single channel.

use super::combfilter::CombFilter;
use super::transientshaper::TransientProcessor;

/// Number of bands in the crossover / transient shaper chain.
pub const BANDS: usize = 3;

/// Band indices, in crossover order.
pub const LOW: usize = 0;
pub const MID: usize = 1;
pub const HIGH: usize = 2;

#[derive(Clone, Copy)]
pub struct CombParams {
    pub delay_ms: f32,
    pub feedback: f32,
    pub mix: f32,
}

/// Per-band transient and comb settings captured once per block.
#[derive(Clone, Copy)]
pub struct BandValues {
    pub attack: f32,
    pub sustain: f32,
    pub gain: f32,
    /// Dip just after a transient, 0.0 (off) to 1.0.
    pub pump: f32,
    pub fast_attack_mult: f32,
    pub fast_release_mult: f32,
    pub slow_attack_mult: f32,
    pub slow_release_mult: f32,
    pub comb: CombParams,
}

/// Per-channel state owned by one band.
pub struct BandState {
    pub trans: TransientProcessor,
    pub comb: CombFilter,
}

impl BandState {
    pub fn new(sr: f32) -> Self {
        // Base times matching legacy defaults (env_attack=5ms, env_release=50ms, slow_mult=4.0)
        const BASE_FAST_ATTACK: f32 = 5.0;
        const BASE_FAST_RELEASE: f32 = 50.0;
        const BASE_SLOW_ATTACK: f32 = 20.0; // 5.0 * 4.0
        const BASE_SLOW_RELEASE: f32 = 200.0; // 50.0 * 4.0

        Self {
            trans: TransientProcessor::new(
                sr,
                BASE_FAST_ATTACK,
                BASE_FAST_RELEASE,
                BASE_SLOW_ATTACK,
                BASE_SLOW_RELEASE,
            ),
            comb: CombFilter::new(sr),
        }
    }

    pub fn reset(&mut self) {
        self.trans.reset();
        self.comb.reset();
    }

    pub fn update_sample_rate(&mut self, sr: f32) {
        self.trans.update_sample_rate(sr);
        self.comb.update_sample_rate(sr);
    }

    /// Grow the comb delay line for the highest internal rate this activation
    /// may use. Allocation happens here (activation), never in `process`.
    pub fn ensure_comb_capacity(&mut self, max_sample_rate: f32) -> bool {
        self.comb.ensure_capacity_for_rate(max_sample_rate)
    }

    /// Push fresh envelope times and comb settings for the coming block.
    /// The multiplication order matches the legacy per-band code so output stays
    /// bit-identical at the default global scales / curve.
    pub fn apply_block(
        &mut self,
        values: &BandValues,
        base_attack_ms: f32,
        base_release_ms: f32,
        env_time_scale: f32,
        env_slow_scale: f32,
        env_curve: f32,
    ) {
        let [fa, fr, sa, sr] = crate::dsp::chain::env_times(
            base_attack_ms,
            base_release_ms,
            values.fast_attack_mult,
            values.fast_release_mult,
            values.slow_attack_mult,
            values.slow_release_mult,
            env_time_scale,
            env_slow_scale,
        );
        self.trans.set_envelope_times(fa, fr, sa, sr);
        self.trans.set_curve(env_curve);
        self.trans.set_pump(values.pump);
        self.comb.set_delay_ms(values.comb.delay_ms);
        self.comb.set_feedback(values.comb.feedback);
        self.comb.set_mix(values.comb.mix);
    }
}
