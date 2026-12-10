use super::combfilter::CombFilter;
use super::crossover::ThreeBandCrossover;
use super::transientshaper::TransientProcessor;

#[derive(Clone, Copy)]
pub struct CombParams {
    pub delay_ms: f32,
    pub feedback: f32,
    pub mix: f32,
}

#[derive(Clone, Copy)]
pub struct ProcessingValues {
    // Smoothed Gains/Levels
    pub input_gain: f32,
    pub output_gain: f32,
    pub mix: f32,

    // Smoothed Transient Settings
    pub low_attack: f32,
    pub low_sustain: f32,
    pub mid_attack: f32,
    pub mid_sustain: f32,
    pub high_attack: f32,
    pub high_sustain: f32,
    pub low_gain: f32,
    pub mid_gain: f32,
    pub high_gain: f32,

    // Crossover
    pub low_freq: f32,
    pub high_freq: f32,

    // Envelope Times (base)
    pub env_attack_ms: f32,
    pub env_release_ms: f32,

    // Per-band envelope multipliers
    pub low_fast_attack_mult: f32,
    pub low_fast_release_mult: f32,
    pub low_slow_attack_mult: f32,
    pub low_slow_release_mult: f32,
    pub mid_fast_attack_mult: f32,
    pub mid_fast_release_mult: f32,
    pub mid_slow_attack_mult: f32,
    pub mid_slow_release_mult: f32,
    pub high_fast_attack_mult: f32,
    pub high_fast_release_mult: f32,
    pub high_slow_attack_mult: f32,
    pub high_slow_release_mult: f32,

    // Comb
    pub web_low: CombParams,
    pub web_mid: CombParams,
    pub web_high: CombParams,

    // Flags
    pub web_mode: bool,
    pub delta: bool,
    pub safety_clip: bool,
    pub dc_blocker: bool,
}

pub struct ChannelProcessor {
    pub crossover: ThreeBandCrossover,

    pub trans_low: TransientProcessor,
    pub trans_mid: TransientProcessor,
    pub trans_high: TransientProcessor,

    pub comb_low: CombFilter,
    pub comb_mid: CombFilter,
    pub comb_high: CombFilter,

    pub dc_state: (f32, f32),
}

impl ChannelProcessor {
    pub fn new(sr: f32) -> Self {
        // Base times matching legacy defaults (env_attack=5ms, env_release=50ms, slow_mult=4.0)
        const BASE_FAST_ATTACK: f32 = 5.0;
        const BASE_FAST_RELEASE: f32 = 50.0;
        const BASE_SLOW_ATTACK: f32 = 20.0;  // 5.0 * 4.0
        const BASE_SLOW_RELEASE: f32 = 200.0; // 50.0 * 4.0

        Self {
            crossover: ThreeBandCrossover::new(sr, 200.0, 4000.0),
            trans_low: TransientProcessor::new(
                sr,
                BASE_FAST_ATTACK,
                BASE_FAST_RELEASE,
                BASE_SLOW_ATTACK,
                BASE_SLOW_RELEASE,
            ),
            trans_mid: TransientProcessor::new(
                sr,
                BASE_FAST_ATTACK,
                BASE_FAST_RELEASE,
                BASE_SLOW_ATTACK,
                BASE_SLOW_RELEASE,
            ),
            trans_high: TransientProcessor::new(
                sr,
                BASE_FAST_ATTACK,
                BASE_FAST_RELEASE,
                BASE_SLOW_ATTACK,
                BASE_SLOW_RELEASE,
            ),
            comb_low: CombFilter::new(sr),
            comb_mid: CombFilter::new(sr),
            comb_high: CombFilter::new(sr),
            dc_state: (0.0, 0.0),
        }
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.trans_low.reset();
        self.trans_mid.reset();
        self.trans_high.reset();
        self.comb_low.reset();
        self.comb_mid.reset();
        self.comb_high.reset();
        self.dc_state = (0.0, 0.0);
    }

    // Returns (Wet, Dry)
    pub fn process(&mut self, input: f32, vals: &ProcessingValues, dc_coeff: f32) -> (f32, f32) {
        let mut dry = input * vals.input_gain;

        // DC Blocker
        if vals.dc_blocker {
            let x0 = dry;
            let (x1, y1) = self.dc_state;
            let y0 = x0 - x1 + dc_coeff * y1;
            // Denormal
            let y0 = if y0.abs() < 1e-20 { 0.0 } else { y0 };
            self.dc_state = (x0, y0);
            dry = y0;
        }

        // Crossover
        let (low, mid, high) = self.crossover.process(dry);

        // Transient Shaping
        let mut p_low = self
            .trans_low
            .process(low, vals.low_attack, vals.low_sustain)
            * vals.low_gain;
        let mut p_mid = self
            .trans_mid
            .process(mid, vals.mid_attack, vals.mid_sustain)
            * vals.mid_gain;
        let mut p_high = self
            .trans_high
            .process(high, vals.high_attack, vals.high_sustain)
            * vals.high_gain;

        // Comb Filtering
        if vals.web_mode {
            p_low = self.comb_low.process(p_low);
            p_mid = self.comb_mid.process(p_mid);
            p_high = self.comb_high.process(p_high);
        }

        let wet = p_low + p_mid + p_high;
        (wet, dry)
    }
}

pub struct SpectralProcessor {
    pub left: ChannelProcessor,
    pub right: ChannelProcessor,
    pub sample_rate: f32,
    pub dc_coeff: f32,
}

impl SpectralProcessor {
    pub fn new(sr: f32) -> Self {
        let mut p = Self {
            left: ChannelProcessor::new(sr),
            right: ChannelProcessor::new(sr),
            sample_rate: sr,
            dc_coeff: 0.0,
        };
        p.update_sample_rate(sr);
        p
    }

    pub fn update_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        // Calculate DC blocker coefficient for ~20Hz cutoff
        let fc = 20.0;
        self.dc_coeff = 1.0 - (std::f32::consts::TAU * fc / sr);

        // Propagate to all DSP blocks so coeffs track the new rate
        self.left.crossover.update_sample_rate(sr);
        self.right.crossover.update_sample_rate(sr);

        self.left.trans_low.update_sample_rate(sr);
        self.left.trans_mid.update_sample_rate(sr);
        self.left.trans_high.update_sample_rate(sr);
        self.right.trans_low.update_sample_rate(sr);
        self.right.trans_mid.update_sample_rate(sr);
        self.right.trans_high.update_sample_rate(sr);

        self.left.comb_low.update_sample_rate(sr);
        self.left.comb_mid.update_sample_rate(sr);
        self.left.comb_high.update_sample_rate(sr);
        self.right.comb_low.update_sample_rate(sr);
        self.right.comb_mid.update_sample_rate(sr);
        self.right.comb_high.update_sample_rate(sr);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn prepare_block(&mut self, vals: &ProcessingValues) {
        // Update Crossover
        self.left
            .crossover
            .set_frequencies(vals.low_freq, vals.high_freq);
        self.right
            .crossover
            .set_frequencies(vals.low_freq, vals.high_freq);

        // Update Envelope Times (per-band)
        // Low band
        self.left.trans_low.set_envelope_times(
            vals.env_attack_ms * vals.low_fast_attack_mult,
            vals.env_release_ms * vals.low_fast_release_mult,
            vals.env_attack_ms * vals.low_slow_attack_mult,
            vals.env_release_ms * vals.low_slow_release_mult,
        );
        self.right.trans_low.set_envelope_times(
            vals.env_attack_ms * vals.low_fast_attack_mult,
            vals.env_release_ms * vals.low_fast_release_mult,
            vals.env_attack_ms * vals.low_slow_attack_mult,
            vals.env_release_ms * vals.low_slow_release_mult,
        );

        // Mid band
        self.left.trans_mid.set_envelope_times(
            vals.env_attack_ms * vals.mid_fast_attack_mult,
            vals.env_release_ms * vals.mid_fast_release_mult,
            vals.env_attack_ms * vals.mid_slow_attack_mult,
            vals.env_release_ms * vals.mid_slow_release_mult,
        );
        self.right.trans_mid.set_envelope_times(
            vals.env_attack_ms * vals.mid_fast_attack_mult,
            vals.env_release_ms * vals.mid_fast_release_mult,
            vals.env_attack_ms * vals.mid_slow_attack_mult,
            vals.env_release_ms * vals.mid_slow_release_mult,
        );

        // High band
        self.left.trans_high.set_envelope_times(
            vals.env_attack_ms * vals.high_fast_attack_mult,
            vals.env_release_ms * vals.high_fast_release_mult,
            vals.env_attack_ms * vals.high_slow_attack_mult,
            vals.env_release_ms * vals.high_slow_release_mult,
        );
        self.right.trans_high.set_envelope_times(
            vals.env_attack_ms * vals.high_fast_attack_mult,
            vals.env_release_ms * vals.high_fast_release_mult,
            vals.env_attack_ms * vals.high_slow_attack_mult,
            vals.env_release_ms * vals.high_slow_release_mult,
        );

        // Update Comb Filters — always keep params fresh so toggling WEB on is instant
        // Low
        self.left.comb_low.set_delay_ms(vals.web_low.delay_ms);
        self.left.comb_low.set_feedback(vals.web_low.feedback);
        self.left.comb_low.set_mix(vals.web_low.mix);
        self.right.comb_low.set_delay_ms(vals.web_low.delay_ms);
        self.right.comb_low.set_feedback(vals.web_low.feedback);
        self.right.comb_low.set_mix(vals.web_low.mix);

        // Mid
        self.left.comb_mid.set_delay_ms(vals.web_mid.delay_ms);
        self.left.comb_mid.set_feedback(vals.web_mid.feedback);
        self.left.comb_mid.set_mix(vals.web_mid.mix);
        self.right.comb_mid.set_delay_ms(vals.web_mid.delay_ms);
        self.right.comb_mid.set_feedback(vals.web_mid.feedback);
        self.right.comb_mid.set_mix(vals.web_mid.mix);

        // High
        self.left.comb_high.set_delay_ms(vals.web_high.delay_ms);
        self.left.comb_high.set_feedback(vals.web_high.feedback);
        self.left.comb_high.set_mix(vals.web_high.mix);
        self.right.comb_high.set_delay_ms(vals.web_high.delay_ms);
        self.right.comb_high.set_feedback(vals.web_high.feedback);
        self.right.comb_high.set_mix(vals.web_high.mix);
    }

    pub fn process_stereo_sample(
        &mut self,
        l_in: f32,
        r_in: f32,
        vals: &ProcessingValues,
    ) -> (f32, f32) {
        let (wet_l, dry_l) = self.left.process(l_in, vals, self.dc_coeff);
        let (wet_r, dry_r) = self.right.process(r_in, vals, self.dc_coeff);

        let (mut final_l, mut final_r) = if vals.delta {
            (wet_l - dry_l, wet_r - dry_r)
        } else {
            let l_mixed = dry_l * (1.0 - vals.mix) + wet_l * vals.mix;
            let r_mixed = dry_r * (1.0 - vals.mix) + wet_r * vals.mix;
            (l_mixed, r_mixed)
        };

        // Output Gain
        final_l *= vals.output_gain;
        final_r *= vals.output_gain;

        // A hostile host or upstream plugin can hand us NaN even though the DSP stages
        // themselves reject non-finite values. NaN survives the dry/wet crossfade and
        // `clamp()`, so turn it into silence before the protection stages.
        final_l = finite_or_zero(final_l);
        final_r = finite_or_zero(final_r);

        // Safety Clip
        if vals.safety_clip {
            final_l = final_l.clamp(-1.0, 1.0);
            final_r = final_r.clamp(-1.0, 1.0);
        }

        (final_l.clamp(-2.0, 2.0), final_r.clamp(-2.0, 2.0))
    }

    pub fn process_mono_sample(&mut self, input: f32, vals: &ProcessingValues) -> f32 {
        let (wet, dry) = self.left.process(input, vals, self.dc_coeff);

        let mut final_out = if vals.delta {
            wet - dry
        } else {
            dry * (1.0 - vals.mix) + wet * vals.mix
        };

        final_out *= vals.output_gain;

        // See the stereo path: NaN can only arrive from outside the DSP stages here.
        final_out = finite_or_zero(final_out);

        if vals.safety_clip {
            final_out = final_out.clamp(-1.0, 1.0);
        }

        final_out.clamp(-2.0, 2.0)
    }
}

/// Replace non-finite samples with silence. Finite audio is passed through bit-exactly.
#[inline]
fn finite_or_zero(sample: f32) -> f32 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}
