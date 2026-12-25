use super::band::{BandState, BANDS, HIGH, LOW, MID};
use super::crossover::ThreeBandCrossover;
use super::oversample::{max_internal_rate, resolve_factor, Factor, Oversampler};
use super::transientshaper::EnvelopeFollower;

pub use super::band::{BandValues, CombParams};

#[derive(Clone, Copy)]
pub struct ProcessingValues {
    // Smoothed Gains/Levels
    pub input_gain: f32,
    pub output_gain: f32,
    pub mix: f32,

    // Per-band transient settings, gains, envelope multipliers and comb settings
    pub bands: [BandValues; BANDS],

    // Crossover
    pub low_freq: f32,
    pub high_freq: f32,

    // Envelope Times (base)
    pub env_attack_ms: f32,
    pub env_release_ms: f32,

    // Global envelope shaping (see ADR-0014). Defaults preserve the pre-Phase-8 behavior.
    pub env_time_scale: f32,
    pub env_slow_scale: f32,
    pub env_curve: f32,

    // Stereo detection routing (see ADR-0015). 0 = independent (bit-exact default),
    // 1 = linked, 2 = mid/side; unknown values fall back to independent.
    pub stereo_mode: u8,
    /// Linked-mode mix between own and mid envelopes, 0.0..=1.0. No effect in modes 0/2.
    pub stereo_link: f32,

    /// Optional oversampling: 0 = off, 1 = 2x, 2 = 4x; unknown values fall back to off.
    pub oversample: u8,

    // Flags
    pub web_mode: bool,
    pub delta: bool,
    pub safety_clip: bool,
    pub dc_blocker: bool,

    /// Safety-clip curve, converted from dB once per block. Only read when
    /// `safety_clip` is on; the default is the hard ±1.0 clamp.
    pub clip: ClipParams,

    // Per-band audition routing. All false = shaped output, unchanged.
    pub solo: [bool; 3],
    pub bypass: [bool; 3],
}

/// Linear coefficients of the safety-clip stage, derived once per block from the
/// user-facing `clip_*` dB parameters so the per-sample path never calls `powf`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipParams {
    /// True when the soft-knee curve is active; false means the hard clamp at `hard`.
    pub soft: bool,
    /// Start of the soft knee: `min(threshold / knee, ceiling)`.
    pub lo: f32,
    /// Linear ceiling, approached asymptotically by the soft curve.
    pub ceiling: f32,
    /// Hard-clamp level used when `soft` is false: `min(threshold, ceiling)`.
    pub hard: f32,
}

impl Default for ClipParams {
    /// Factory defaults (threshold, knee, ceiling at 0 dB): hard clamp at ±1.0.
    fn default() -> Self {
        Self {
            soft: false,
            lo: 1.0,
            ceiling: 1.0,
            hard: 1.0,
        }
    }
}

impl ClipParams {
    /// Convert the dB parameters into linear coefficients.
    ///
    /// `knee_db == 0` or a ceiling at/under the knee start falls back to the hard clamp,
    /// matching `clamp(x, -min(t, c), min(t, c))` bit-for-bit.
    pub fn from_db(soft: bool, threshold_db: f32, knee_db: f32, ceiling_db: f32) -> Self {
        let threshold = 10.0_f32.powf(threshold_db / 20.0);
        let knee = 10.0_f32.powf(knee_db / 20.0);
        let ceiling = 10.0_f32.powf(ceiling_db / 20.0);
        let lo = (threshold / knee).min(ceiling);
        Self {
            soft: soft && knee_db > 0.0 && ceiling > lo,
            lo,
            ceiling,
            hard: threshold.min(ceiling),
        }
    }
}

/// Extra detector used only by linked mode: splits the mid signal into the three bands
/// and runs a fast/slow follower pair per band, mirroring the per-band envelope times.
struct LinkedDetector {
    crossover: ThreeBandCrossover,
    fast: [EnvelopeFollower; BANDS],
    slow: [EnvelopeFollower; BANDS],
}

impl LinkedDetector {
    fn new(sr: f32) -> Self {
        Self {
            crossover: ThreeBandCrossover::new(sr, 200.0, 4000.0),
            fast: std::array::from_fn(|_| EnvelopeFollower::new(sr, 5.0, 50.0)),
            slow: std::array::from_fn(|_| EnvelopeFollower::new(sr, 20.0, 200.0)),
        }
    }

    fn update_sample_rate(&mut self, sr: f32) {
        self.crossover.update_sample_rate(sr);
        for follower in self.fast.iter_mut().chain(self.slow.iter_mut()) {
            follower.update_sample_rate(sr);
        }
    }

    fn reset(&mut self) {
        self.crossover.reset();
        for follower in self.fast.iter_mut().chain(self.slow.iter_mut()) {
            follower.reset();
        }
    }

    fn apply_block(&mut self, vals: &ProcessingValues) {
        self.crossover
            .set_frequencies(vals.low_freq, vals.high_freq);
        for band in 0..BANDS {
            let values = &vals.bands[band];
            let [fa, fr, sa, sr] = env_times(
                vals.env_attack_ms,
                vals.env_release_ms,
                values.fast_attack_mult,
                values.fast_release_mult,
                values.slow_attack_mult,
                values.slow_release_mult,
                vals.env_time_scale,
                vals.env_slow_scale,
            );
            self.fast[band].set_times(fa, fr);
            self.slow[band].set_times(sa, sr);
            self.fast[band].set_curve(vals.env_curve);
            self.slow[band].set_curve(vals.env_curve);
        }
    }

    /// Tick all six mid followers for one sample and return `(fast, slow)` per band.
    #[inline]
    fn process(&mut self, mid: f32) -> [(f32, f32); BANDS] {
        let (low, mid_band, high) = self.crossover.process(mid);
        let inputs = [low, mid_band, high];
        let mut envelopes = [(0.0_f32, 0.0_f32); BANDS];
        for band in 0..BANDS {
            envelopes[band] = (
                self.fast[band].process(inputs[band]),
                self.slow[band].process(inputs[band]),
            );
        }
        envelopes
    }
}

pub struct ChannelProcessor {
    pub crossover: ThreeBandCrossover,

    pub bands: [BandState; BANDS],

    pub dc_state: (f32, f32),

    /// Smoothed audition routing: 1.0 = audible / processed, 0.0 = silent / raw.
    /// Both triples settle at 1.0, which is the bit-exact default path.
    band_gate: [f32; 3],
    band_mix: [f32; 3],
    solo: [bool; 3],
    bypass: [bool; 3],
    routing_step: f32,
    routing_active: bool,
    /// Web-mode crossfade position: 0.0 = shaped dry, 1.0 = full comb output.
    web_mix: f32,
    /// Per-sample linear increment over the 10 ms Web fade.
    web_step: f32,
    /// False until the first processed sample; activation/reset snap to target.
    web_primed: bool,
    /// True while the comb delay lines hold signal that must be cleared once off.
    comb_dirty: bool,
}

impl ChannelProcessor {
    pub fn new(sr: f32) -> Self {
        Self {
            crossover: ThreeBandCrossover::new(sr, 200.0, 4000.0),
            bands: [BandState::new(sr), BandState::new(sr), BandState::new(sr)],
            dc_state: (0.0, 0.0),
            band_gate: [1.0; 3],
            band_mix: [1.0; 3],
            solo: [false; 3],
            bypass: [false; 3],
            routing_step: routing_step(sr),
            routing_active: false,
            web_mix: 0.0,
            web_step: web_fade_step(sr),
            web_primed: false,
            comb_dirty: false,
        }
    }

    /// Snapshot the audition routing for the coming block. `routing_active` stays
    /// false while every target and every current value is the neutral 1.0, which
    /// keeps the default render on the original `p_low + p_mid + p_high` path.
    fn set_routing(&mut self, solo: [bool; 3], bypass: [bool; 3], sample_rate: f32) {
        self.solo = solo;
        self.bypass = bypass;
        self.routing_step = routing_step(sample_rate);
        self.routing_active = solo.iter().any(|&s| s)
            || bypass.iter().any(|&b| b)
            || self.band_gate != [1.0; 3]
            || self.band_mix != [1.0; 3];
    }

    /// One step of the per-sample crossfade. Solo decides audibility, bypass selects
    /// raw vs. shaped content; a band can be soloed *and* bypassed (heard clean).
    fn advance_routing(&mut self) {
        let any_solo = self.solo[0] || self.solo[1] || self.solo[2];
        for band in 0..3 {
            let gate_target = if any_solo && !self.solo[band] {
                0.0
            } else {
                1.0
            };
            let mix_target = if self.bypass[band] { 0.0 } else { 1.0 };
            self.band_gate[band] = approach(self.band_gate[band], gate_target, self.routing_step);
            self.band_mix[band] = approach(self.band_mix[band], mix_target, self.routing_step);
        }
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        for band in &mut self.bands {
            band.reset();
        }
        self.dc_state = (0.0, 0.0);
        self.band_gate = [1.0; 3];
        self.band_mix = [1.0; 3];
        self.solo = [false; 3];
        self.bypass = [false; 3];
        self.routing_active = false;
        self.web_mix = 0.0;
        self.web_primed = false;
        self.comb_dirty = false;
    }

    /// Push fresh per-band envelope times and comb settings for the coming block.
    pub fn apply_block(
        &mut self,
        bands: &[BandValues; BANDS],
        base_attack_ms: f32,
        base_release_ms: f32,
        env_time_scale: f32,
        env_slow_scale: f32,
        env_curve: f32,
    ) {
        for (state, values) in self.bands.iter_mut().zip(bands) {
            state.apply_block(
                values,
                base_attack_ms,
                base_release_ms,
                env_time_scale,
                env_slow_scale,
                env_curve,
            );
        }
    }

    /// Reserve comb delay capacity for the highest internal rate an activation
    /// at `max_sample_rate` can use. Called from `new()` / `activate()` only.
    pub fn ensure_comb_capacity(&mut self, max_sample_rate: f32) -> bool {
        let mut ok = true;
        for band in &mut self.bands {
            ok &= band.ensure_comb_capacity(max_sample_rate);
        }
        ok
    }

    // Returns (Wet, Reference). The reference is the phase-matched sum of the raw
    // (unshaped, un-gained, pre-Web, pre-audition) crossover bands, so Mix and Delta
    // stay phase-aligned with the wet path at the crossovers.
    pub fn process(&mut self, input: f32, vals: &ProcessingValues, dc_coeff: f32) -> (f32, f32) {
        self.process_with_input_gain(input, vals, dc_coeff, vals.input_gain)
    }

    /// Same as `process`, but with a per-sample input gain supplied by the shared
    /// cross-channel ramp. The gain is applied first and the result sanitized.
    fn process_with_input_gain(
        &mut self,
        input: f32,
        vals: &ProcessingValues,
        dc_coeff: f32,
        input_gain: f32,
    ) -> (f32, f32) {
        let dry = self.preprocess_input(input, vals, dc_coeff, input_gain);
        self.process_preprocessed(dry, vals, None, 0.0)
    }

    /// Input gain, NaN/Inf sanitization and optional DC blocking. Kept separate so
    /// linked mode can derive the mid detector input from the same prepared samples.
    fn preprocess_input(
        &mut self,
        input: f32,
        vals: &ProcessingValues,
        dc_coeff: f32,
        input_gain: f32,
    ) -> f32 {
        // Apply input gain first, then sanitize so NaN/Inf/overflow becomes silence
        // before it can poison the DC blocker or any downstream state (0.0 * NaN is NaN).
        let mut dry = finite_or_zero(input * input_gain);

        // DC Blocker
        if vals.dc_blocker {
            let (mut x1, mut y1) = self.dc_state;
            if !x1.is_finite() || !y1.is_finite() {
                x1 = 0.0;
                y1 = 0.0;
            }
            let x0 = dry;
            let mut y0 = x0 - x1 + dc_coeff * y1;
            if !y0.is_finite() {
                y0 = 0.0;
            }
            // Denormal
            if y0.abs() < 1e-20 {
                y0 = 0.0;
            }
            self.dc_state = (x0, y0);
            dry = y0;
        }
        dry
    }

    /// Run crossover, transient shaping, Web and audition routing on a prepared input.
    fn process_preprocessed(
        &mut self,
        dry: f32,
        vals: &ProcessingValues,
        linked_mid: Option<[(f32, f32); BANDS]>,
        link: f32,
    ) -> (f32, f32) {
        // Crossover
        let (low, mid, high) = self.crossover.process(dry);
        // Raw band reference captured before shaping, band gain, Web or audition.
        let reference = low + mid + high;
        let band_inputs = [low, mid, high];

        // Transient Shaping
        let mut p: [f32; BANDS] = if let Some(mid_envs) = linked_mid {
            let link = if link.is_finite() {
                link.clamp(0.0, 1.0)
            } else {
                0.0
            };
            std::array::from_fn(|band| {
                let values = &vals.bands[band];
                self.bands[band].trans.process_linked(
                    band_inputs[band],
                    mid_envs[band].0,
                    mid_envs[band].1,
                    link,
                    values.attack,
                    values.sustain,
                ) * values.gain
            })
        } else {
            std::array::from_fn(|band| {
                let values = &vals.bands[band];
                self.bands[band]
                    .trans
                    .process(band_inputs[band], values.attack, values.sustain)
                    * values.gain
            })
        };

        // Web mode crossfade. Fully on keeps the original comb-only path; fully off
        // skips the combs. Transitions ramp linearly over 10 ms from the current
        // position, and a completed fade-out clears the delay lines once.
        let web_target = if vals.web_mode { 1.0 } else { 0.0 };
        if !self.web_primed {
            self.web_mix = web_target;
            self.web_primed = true;
        }
        if self.web_mix != web_target {
            self.web_mix = approach(self.web_mix, web_target, self.web_step);
        }
        if self.web_mix == 1.0 {
            for (state, sample) in self.bands.iter_mut().zip(p.iter_mut()) {
                *sample = state.comb.process(*sample);
            }
            self.comb_dirty = true;
        } else if self.web_mix > 0.0 {
            let mix = self.web_mix;
            for (state, sample) in self.bands.iter_mut().zip(p.iter_mut()) {
                let wet = state.comb.process(*sample);
                *sample += (wet - *sample) * mix;
            }
            self.comb_dirty = true;
        } else if self.comb_dirty {
            for band in &mut self.bands {
                band.comb.invalidate_history();
            }
            self.comb_dirty = false;
        }

        // Audition routing. The neutral path is the original sum so all-off output is
        // bit-identical; when a gate or bypass is moving, blend raw vs. processed and
        // fade the band in or out over ~15 ms.
        let wet = if self.routing_active {
            self.advance_routing();
            blend_band(
                band_inputs[LOW],
                p[LOW],
                self.band_mix[LOW],
                self.band_gate[LOW],
            ) + blend_band(
                band_inputs[MID],
                p[MID],
                self.band_mix[MID],
                self.band_gate[MID],
            ) + blend_band(
                band_inputs[HIGH],
                p[HIGH],
                self.band_mix[HIGH],
                self.band_gate[HIGH],
            )
        } else {
            p[LOW] + p[MID] + p[HIGH]
        };
        (wet, reference)
    }
}

/// Per-sample linear gain ramp for the shared input/output gains.
/// Changes ramp over `ramp_samples` samples, snapping to the exact target on the
/// final sample. The first block after activation/reset jumps straight to target.
struct GainRamp {
    current: f32,
    target: f32,
    step: f32,
    remaining: u32,
    ramp_samples: u32,
    primed: bool,
}

impl GainRamp {
    fn new(ramp_samples: u32) -> Self {
        Self {
            current: 0.0,
            target: 0.0,
            step: 0.0,
            remaining: 0,
            ramp_samples: ramp_samples.max(1),
            primed: false,
        }
    }

    fn configure(&mut self, ramp_samples: u32) {
        self.ramp_samples = ramp_samples.max(1);
        self.reset();
    }

    fn reset(&mut self) {
        self.current = 0.0;
        self.target = 0.0;
        self.step = 0.0;
        self.remaining = 0;
        self.primed = false;
    }

    /// Set the block target. Unchanged targets leave the gain bit-identical.
    #[inline]
    fn set_target(&mut self, target: f32) {
        let target = if target.is_finite() { target } else { 0.0 };
        if !self.primed {
            self.primed = true;
            self.current = target;
            self.target = target;
            self.remaining = 0;
            self.step = 0.0;
        } else if target != self.target {
            self.target = target;
            let samples = self.ramp_samples.max(1);
            self.remaining = samples;
            self.step = (target - self.current) / samples as f32;
        }
    }

    #[inline]
    fn next(&mut self) -> f32 {
        if self.remaining > 0 {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.current = self.target;
            } else {
                self.current += self.step;
            }
        }
        self.current
    }
}

/// Ramp length for gain changes: ceil(10 ms * sample rate), minimum one sample.
#[inline]
fn gain_ramp_samples(sample_rate: f32) -> u32 {
    let samples = (0.010_f64 * f64::from(sample_rate)).ceil();
    if samples.is_finite() && samples >= 1.0 {
        samples as u32
    } else {
        1
    }
}

pub struct SpectralProcessor {
    pub left: ChannelProcessor,
    pub right: ChannelProcessor,
    pub sample_rate: f32,
    pub dc_coeff: f32,
    internal_rate: f32,
    active_factor: Factor,
    input_gain_ramp: GainRamp,
    output_gain_ramp: GainRamp,
    linked_detector: LinkedDetector,
    oversampler: Oversampler,
}

impl SpectralProcessor {
    pub fn new(sr: f32) -> Self {
        let ramp_samples = gain_ramp_samples(sr);
        let mut p = Self {
            left: ChannelProcessor::new(sr),
            right: ChannelProcessor::new(sr),
            sample_rate: sr,
            dc_coeff: 0.0,
            internal_rate: sr,
            active_factor: Factor::Off,
            input_gain_ramp: GainRamp::new(ramp_samples),
            output_gain_ramp: GainRamp::new(ramp_samples),
            linked_detector: LinkedDetector::new(sr),
            oversampler: Oversampler::new(),
        };
        let _ = p.update_sample_rate(sr);
        p
    }

    /// Host activation / sample-rate setup. May allocate (comb capacity for the
    /// highest supported oversampling factor at this host rate); never called
    /// from `process()`. Returns `false` if that reservation fails.
    pub fn update_sample_rate(&mut self, sr: f32) -> bool {
        self.sample_rate = sr;
        let max_rate = max_internal_rate(sr).max(sr);
        let mut ok = true;
        ok &= self.left.ensure_comb_capacity(max_rate);
        ok &= self.right.ensure_comb_capacity(max_rate);
        self.configure_internal_rate(Factor::Off);
        ok
    }

    /// Reconfigure every DSP block for `factor` at the current host rate and
    /// clear DSP histories (coefficients change; the host also restarts audio
    /// for a latency change). Allocation-free: comb capacity was preallocated
    /// by `new()` / `update_sample_rate()`.
    fn configure_internal_rate(&mut self, factor: Factor) {
        let internal_rate = self.sample_rate * factor.multiplier() as f32;
        self.active_factor = factor;
        self.internal_rate = internal_rate;
        self.oversampler.set_factor(factor);

        // Calculate DC blocker coefficient for ~20Hz cutoff at the active rate.
        let fc = 20.0;
        self.dc_coeff = 1.0 - (std::f32::consts::TAU * fc / internal_rate);
        let ramp_samples = gain_ramp_samples(internal_rate);
        // Activation/rate setup snaps gains to their targets instead of ramping.
        self.input_gain_ramp.configure(ramp_samples);
        self.output_gain_ramp.configure(ramp_samples);

        // Propagate to all DSP blocks so coeffs track the active rate.
        self.left.crossover.update_sample_rate(internal_rate);
        self.right.crossover.update_sample_rate(internal_rate);
        self.linked_detector.update_sample_rate(internal_rate);

        for ch in [&mut self.left, &mut self.right] {
            for band in &mut ch.bands {
                band.update_sample_rate(internal_rate);
            }
            ch.routing_step = routing_step(internal_rate);
            ch.web_step = web_fade_step(internal_rate);
            // Activation/reset snaps Web to its current target instead of fading.
            ch.web_primed = false;
        }

        // Coefficients/ring sizes may have changed; start from clean state.
        self.left.reset();
        self.right.reset();
        self.linked_detector.reset();
        self.oversampler.reset();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.input_gain_ramp.reset();
        self.output_gain_ramp.reset();
        self.linked_detector.reset();
        self.oversampler.reset();
    }

    /// Host-visible latency of the currently configured processing factor.
    pub fn latency_samples(&self) -> u32 {
        self.active_factor.latency_samples()
    }

    pub fn prepare_block(&mut self, vals: &ProcessingValues) {
        let desired = resolve_factor(vals.oversample, self.sample_rate);
        if desired != self.active_factor {
            self.configure_internal_rate(desired);
        }

        self.input_gain_ramp.set_target(vals.input_gain);
        self.output_gain_ramp.set_target(vals.output_gain);

        // Update Crossover
        self.left
            .crossover
            .set_frequencies(vals.low_freq, vals.high_freq);
        self.right
            .crossover
            .set_frequencies(vals.low_freq, vals.high_freq);
        self.linked_detector.apply_block(vals);

        self.left
            .set_routing(vals.solo, vals.bypass, self.internal_rate);
        self.right
            .set_routing(vals.solo, vals.bypass, self.internal_rate);

        for ch in [&mut self.left, &mut self.right] {
            ch.apply_block(
                &vals.bands,
                vals.env_attack_ms,
                vals.env_release_ms,
                vals.env_time_scale,
                vals.env_slow_scale,
                vals.env_curve,
            );
        }
    }

    pub fn process_stereo_sample(
        &mut self,
        l_in: f32,
        r_in: f32,
        vals: &ProcessingValues,
    ) -> (f32, f32) {
        if self.active_factor == Factor::Off {
            return self.process_stereo_internal(l_in, r_in, vals, HOST_OUTPUT_CEILING);
        }

        let mut in_l = [0.0_f32; 4];
        let mut in_r = [0.0_f32; 4];
        let count = self.oversampler.upsample(0, l_in, &mut in_l);
        let _ = self.oversampler.upsample(1, r_in, &mut in_r);

        let mut out_l = [0.0_f32; 4];
        let mut out_r = [0.0_f32; 4];
        for index in 0..count {
            let (l, r) = self.process_stereo_internal(
                in_l[index],
                in_r[index],
                vals,
                OVERSAMPLED_INTERNAL_CEILING,
            );
            out_l[index] = l;
            out_r[index] = r;
        }
        (
            finalize_oversampled(self.oversampler.downsample(0, &out_l)),
            finalize_oversampled(self.oversampler.downsample(1, &out_r)),
        )
    }

    #[inline]
    fn process_stereo_internal(
        &mut self,
        l_in: f32,
        r_in: f32,
        vals: &ProcessingValues,
        ceiling: f32,
    ) -> (f32, f32) {
        // Unknown mode values behave like independent mode.
        let stereo_mode = if vals.stereo_mode <= 2 {
            vals.stereo_mode
        } else {
            0
        };
        match stereo_mode {
            0 => {
                let input_gain = self.input_gain_ramp.next();
                let (wet_l, dry_l) =
                    self.left
                        .process_with_input_gain(l_in, vals, self.dc_coeff, input_gain);
                let (wet_r, dry_r) =
                    self.right
                        .process_with_input_gain(r_in, vals, self.dc_coeff, input_gain);

                // Output Gain (shared ramp): one step per stereo frame for both channels.
                let output_gain = self.output_gain_ramp.next();

                (
                    finalize_sample_at(wet_l, dry_l, vals, output_gain, ceiling),
                    finalize_sample_at(wet_r, dry_r, vals, output_gain, ceiling),
                )
            }
            1 => {
                let input_gain = self.input_gain_ramp.next();
                let left_dry = self
                    .left
                    .preprocess_input(l_in, vals, self.dc_coeff, input_gain);
                let right_dry = self
                    .right
                    .preprocess_input(r_in, vals, self.dc_coeff, input_gain);
                let mid_dry = finite_or_zero(0.5 * (left_dry + right_dry));
                let mid_envs = self.linked_detector.process(mid_dry);
                let (wet_l, dry_l) = self.left.process_preprocessed(
                    left_dry,
                    vals,
                    Some(mid_envs),
                    vals.stereo_link,
                );
                let (wet_r, dry_r) = self.right.process_preprocessed(
                    right_dry,
                    vals,
                    Some(mid_envs),
                    vals.stereo_link,
                );
                let output_gain = self.output_gain_ramp.next();
                (
                    finalize_sample_at(wet_l, dry_l, vals, output_gain, ceiling),
                    finalize_sample_at(wet_r, dry_r, vals, output_gain, ceiling),
                )
            }
            _ => {
                let input_gain = self.input_gain_ramp.next();
                let (mid_in, side_in) = encode_mid_side(l_in, r_in);
                let (wet_m, dry_m) =
                    self.left
                        .process_with_input_gain(mid_in, vals, self.dc_coeff, input_gain);
                let (wet_s, dry_s) =
                    self.right
                        .process_with_input_gain(side_in, vals, self.dc_coeff, input_gain);
                // Decode before the per-channel finalizer so Mix/Delta/Gain/Clip run on
                // the decoded L/R axis and the safety clamp stays meaningful.
                let (wet_l, wet_r) = decode_mid_side(wet_m, wet_s);
                let (dry_l, dry_r) = decode_mid_side(dry_m, dry_s);
                let output_gain = self.output_gain_ramp.next();
                (
                    finalize_sample_at(wet_l, dry_l, vals, output_gain, ceiling),
                    finalize_sample_at(wet_r, dry_r, vals, output_gain, ceiling),
                )
            }
        }
    }

    pub fn process_mono_sample(&mut self, input: f32, vals: &ProcessingValues) -> f32 {
        if self.active_factor == Factor::Off {
            return self.process_mono_internal(input, vals, HOST_OUTPUT_CEILING);
        }

        let mut in_buf = [0.0_f32; 4];
        let count = self.oversampler.upsample(0, input, &mut in_buf);
        let mut out_buf = [0.0_f32; 4];
        for index in 0..count {
            out_buf[index] =
                self.process_mono_internal(in_buf[index], vals, OVERSAMPLED_INTERNAL_CEILING);
        }
        finalize_oversampled(self.oversampler.downsample(0, &out_buf))
    }

    #[inline]
    fn process_mono_internal(&mut self, input: f32, vals: &ProcessingValues, ceiling: f32) -> f32 {
        let input_gain = self.input_gain_ramp.next();
        let (wet, dry) = self
            .left
            .process_with_input_gain(input, vals, self.dc_coeff, input_gain);

        let output_gain = self.output_gain_ramp.next();
        finalize_sample_at(wet, dry, vals, output_gain, ceiling)
    }
}

/// Host-rate output ceiling (the documented unconditional ±2.0 backstop).
const HOST_OUTPUT_CEILING: f32 = 2.0;
/// Internal-rate ceiling while oversampling. A hard-limited signal band-limited by
/// the linear-phase decimation filter shows ~9 % Gibbs overshoot; keeping the
/// internal ceiling slightly below 2.0 leaves room so the reconstruction lands at
/// or below the host ±2.0 ceiling without needing a host-rate nonlinear clamp on
/// ordinary hot signals. The host ceiling is still enforced after decimation for
/// hostile/worst-case inputs.
const OVERSAMPLED_INTERNAL_CEILING: f32 = 1.8;

/// Mid/side encode used by stereo mode 2: `M = (L + R)/2`, `S = (L - R)/2`.
#[inline]
fn encode_mid_side(left: f32, right: f32) -> (f32, f32) {
    (0.5 * (left + right), 0.5 * (left - right))
}

/// Mid/side decode: `L = M + S`, `R = M - S`.
#[inline]
fn decode_mid_side(mid: f32, side: f32) -> (f32, f32) {
    (mid + side, mid - side)
}

/// Final per-sample output stage shared by the mono and stereo paths: Delta/Mix
/// crossfade, output gain, non-finite guard, optional Safety Clip and a final
/// symmetric ceiling. The caller advances the output-gain ramp once per frame.
#[inline]
fn finalize_sample_at(
    wet: f32,
    dry: f32,
    vals: &ProcessingValues,
    output_gain: f32,
    ceiling: f32,
) -> f32 {
    let mut out = if vals.delta {
        wet - dry
    } else {
        dry * (1.0 - vals.mix) + wet * vals.mix
    };

    out *= output_gain;

    // A hostile host or upstream plugin can hand us NaN even though the DSP stages
    // themselves reject non-finite values. NaN survives the dry/wet crossfade and
    // `clamp()`, so turn it into silence before the protection stages.
    out = finite_or_zero(out);

    // Safety Clip
    if vals.safety_clip {
        out = safety_clip_sample(out, &vals.clip);
    }

    out.clamp(-ceiling, ceiling)
}

/// Host-ceiling convenience wrapper used by the reference tests.
#[cfg(test)]
#[inline]
fn finalize_sample(wet: f32, dry: f32, vals: &ProcessingValues, output_gain: f32) -> f32 {
    finalize_sample_at(wet, dry, vals, output_gain, HOST_OUTPUT_CEILING)
}

/// Memoryless safety-clip transfer function.
///
/// The hard branch is the original `clamp(-L, L)`. The soft branch leaves samples up
/// to `lo` untouched and then saturates monotonically towards `ceiling` with slope 1
/// at `lo` (no corner on entry). No tables, logs or `powf` per sample.
#[inline]
fn safety_clip_sample(x: f32, clip: &ClipParams) -> f32 {
    if !clip.soft {
        return x.clamp(-clip.hard, clip.hard);
    }
    let a = x.abs();
    if a <= clip.lo {
        return x;
    }
    // Equivalent to `u = (a - lo) / (c - lo); lo + (c - lo) * u / (1 + u)`, arranged
    // so a huge `a` cannot overflow the intermediate product into NaN.
    let width = clip.ceiling - clip.lo;
    let above = a - clip.lo;
    let m = clip.lo + width * (above / (above + width));
    m.copysign(x)
}

/// Host-rate postcondition for the oversampled path: the half-band FIR can ring
/// slightly past the internal ±2.0 clamp after a hard-limited transient, so keep
/// the documented finite ±2.0 output guarantee after decimation too. The default
/// off path does not go through this helper.
#[inline]
fn finalize_oversampled(sample: f32) -> f32 {
    finite_or_zero(sample).clamp(-HOST_OUTPUT_CEILING, HOST_OUTPUT_CEILING)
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

/// Crossfade time for a solo/bypass toggle, in milliseconds.
const ROUTING_RAMP_MS: f32 = 15.0;

/// Crossfade time for switching Web mode on or off, in milliseconds.
const WEB_FADE_MS: f32 = 10.0;

/// Per-sample increment that traverses 0.0 -> 1.0 in [`WEB_FADE_MS`].
#[inline]
fn web_fade_step(sample_rate: f32) -> f32 {
    let step = 1.0 / (WEB_FADE_MS * 0.001 * sample_rate);
    if step.is_finite() && step > 0.0 {
        step
    } else {
        1.0
    }
}

/// Per-sample increment that traverses 0.0 -> 1.0 in [`ROUTING_RAMP_MS`].
#[inline]
fn routing_step(sample_rate: f32) -> f32 {
    let step = 1.0 / (ROUTING_RAMP_MS * 0.001 * sample_rate);
    if step.is_finite() && step > 0.0 {
        step
    } else {
        1.0
    }
}

/// Compute the four envelope times for one band from the base times, per-band multipliers and
/// the global scales. The global scales are appended last so the existing per-band products
/// stay in the same multiplication order: at `t_scale == 1.0 && s_scale == 1.0` this is
/// bit-identical to the previous `base * mult` products.
#[inline]
#[allow(clippy::too_many_arguments)]
pub(crate) fn env_times(
    base_attack_ms: f32,
    base_release_ms: f32,
    fast_attack_mult: f32,
    fast_release_mult: f32,
    slow_attack_mult: f32,
    slow_release_mult: f32,
    env_time_scale: f32,
    env_slow_scale: f32,
) -> [f32; 4] {
    [
        (base_attack_ms * fast_attack_mult) * env_time_scale,
        (base_release_ms * fast_release_mult) * env_time_scale,
        ((base_attack_ms * slow_attack_mult) * env_slow_scale) * env_time_scale,
        ((base_release_ms * slow_release_mult) * env_slow_scale) * env_time_scale,
    ]
}

/// Move `current` towards `target` by at most `step`, snapping exactly on arrival so
/// settled values are exactly `0.0`/`1.0`.
#[inline]
fn approach(current: f32, target: f32, step: f32) -> f32 {
    if !current.is_finite() {
        return target;
    }
    let delta = target - current;
    if delta.abs() <= step {
        target
    } else if delta > 0.0 {
        current + step
    } else {
        current - step
    }
}

/// Select raw or shaped band content, then apply the audibility gate.
///
/// The `mix == 1.0` / `mix == 0.0` branches make the settled endpoints exact, so a
/// soloed band is bit-identical to its processed signal and a bypassed band to the raw
/// crossover output.
#[inline]
fn blend_band(raw: f32, processed: f32, mix: f32, gate: f32) -> f32 {
    let shaped = if mix == 1.0 {
        processed
    } else if mix == 0.0 {
        raw
    } else {
        raw + (processed - raw) * mix
    };
    shaped * gate
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_values() -> ProcessingValues {
        let band = |delay_ms: f32| BandValues {
            attack: 0.0,
            sustain: 0.0,
            gain: 1.0,
            fast_attack_mult: 1.0,
            fast_release_mult: 1.0,
            slow_attack_mult: 4.0,
            slow_release_mult: 4.0,
            pump: 0.0,
            comb: CombParams {
                delay_ms,
                feedback: 0.5,
                mix: 0.5,
            },
        };
        ProcessingValues {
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
        }
    }

    fn run(processor: &mut ChannelProcessor, vals: &mut ProcessingValues, samples: usize, sr: f32) {
        processor.set_routing(vals.solo, vals.bypass, sr);
        for i in 0..samples {
            let x = 0.5 * (std::f32::consts::TAU * 1_000.0 * i as f32 / sr).sin();
            let _ = processor.process(x, vals, 0.0);
        }
    }

    #[test]
    fn neutral_routing_keeps_the_original_sum_path() {
        let sr = 48_000.0;
        let mut processor = ChannelProcessor::new(sr);
        let mut vals = base_values();
        processor.set_routing(vals.solo, vals.bypass, sr);
        assert!(!processor.routing_active);
        assert_eq!(processor.band_gate, [1.0; 3]);
        assert_eq!(processor.band_mix, [1.0; 3]);

        vals.solo = [true, false, true];
        processor.set_routing(vals.solo, vals.bypass, sr);
        assert!(processor.routing_active);
    }

    #[test]
    fn solo_decides_audibility_for_every_combination() {
        let sr = 48_000.0;
        let mut vals = base_values();

        for mask in 0..8u8 {
            let solo = [mask & 0b001 != 0, mask & 0b010 != 0, mask & 0b100 != 0];
            let mut processor = ChannelProcessor::new(sr);
            vals.solo = solo;
            run(&mut processor, &mut vals, 2_048, sr); // 42 ms > 15 ms ramp

            let expected = if solo.iter().any(|&s| s) {
                solo.map(|s| if s { 1.0 } else { 0.0 })
            } else {
                [1.0; 3]
            };
            assert_eq!(processor.band_gate, expected, "solo mask {mask:03b}");
            assert_eq!(processor.band_mix, [1.0; 3], "solo must not bypass");
        }
    }

    #[test]
    fn bypass_selects_raw_content_and_solo_wins_over_bypass() {
        let sr = 48_000.0;
        let mut vals = base_values();

        vals.bypass = [false, true, false];
        let mut processor = ChannelProcessor::new(sr);
        run(&mut processor, &mut vals, 2_048, sr);
        assert_eq!(processor.band_gate, [1.0; 3]);
        assert_eq!(processor.band_mix, [1.0, 0.0, 1.0]);

        // A bypassed band can still be soloed: heard, but clean.
        vals.solo = [false, true, false];
        vals.bypass = [false, true, false];
        run(&mut processor, &mut vals, 2_048, sr);
        assert_eq!(processor.band_gate, [0.0, 1.0, 0.0]);
        assert_eq!(processor.band_mix, [1.0, 0.0, 1.0]);
    }

    #[test]
    fn soft_clip_matches_proposal_transfer_table() {
        // Threshold 0 dBFS, ceiling 0 dBFS, knee 6 dB: lo ≈ 0.501.
        let clip = ClipParams::from_db(true, 0.0, 6.0, 0.0);
        assert!(clip.soft);
        for (input, expected) in [
            (0.50_f32, 0.500_f32),
            (0.707, 0.647),
            (1.0, 0.751),
            (2.0, 0.875),
            (4.0, 0.938),
        ] {
            let got = safety_clip_sample(input, &clip);
            assert!(
                (got - expected).abs() < 0.002,
                "soft clip({input}) = {got}, expected ≈ {expected}"
            );
            assert!(got.is_finite());
            assert!(got <= clip.ceiling);
            let negative = safety_clip_sample(-input, &clip);
            assert_eq!(negative, -got, "curve must be odd-symmetric");
        }

        // Below the knee passes through bit-exactly; the input above it is compressed.
        assert_eq!(
            safety_clip_sample(0.50, &clip).to_bits(),
            0.50_f32.to_bits()
        );
        assert_eq!(safety_clip_sample(-0.25, &clip), -0.25);
        assert_eq!(
            safety_clip_sample(-0.0, &clip).to_bits(),
            (-0.0_f32).to_bits(),
            "copysign/below-knee path must preserve -0.0"
        );
        assert!(safety_clip_sample(1.0, &clip) < 1.0);

        // 0..4 fs in 0.25 steps: transparent below `lo`, never above the ceiling or the input.
        for step in 0..=16 {
            let a = step as f32 * 0.25;
            let y = safety_clip_sample(a, &clip);
            assert!(y.is_finite() && y >= 0.0 && y <= clip.ceiling);
            if a <= clip.lo {
                assert_eq!(y.to_bits(), a.to_bits(), "below-knee input changed at {a}");
            } else {
                assert!(y <= a, "above-knee output {y} exceeded input {a}");
            }
        }

        // Knee zero or ceiling at/under knee start falls back to the hard clamp.
        let no_knee = ClipParams::from_db(true, -6.0, 0.0, -3.0);
        assert!(!no_knee.soft);
        let hard = ClipParams::from_db(false, -6.0, 6.0, -3.0);
        for x in [-2.0_f32, -0.8, -0.25, 0.0, 0.25, 0.8, 2.0] {
            let expected = x.clamp(-hard.hard, hard.hard);
            assert_eq!(
                safety_clip_sample(x, &no_knee).to_bits(),
                expected.to_bits()
            );
            assert_eq!(safety_clip_sample(x, &hard).to_bits(), expected.to_bits());
        }
    }

    #[test]
    fn soft_clip_is_monotonic_and_within_bounds() {
        let clip = ClipParams::from_db(true, 0.0, 6.0, 0.0);
        let mut previous = safety_clip_sample(-4.0, &clip);
        for i in 0..=10_000 {
            let x = -4.0 + 8.0 * i as f32 / 10_000.0;
            let y = safety_clip_sample(x, &clip);
            assert!(y.is_finite());
            assert!(y.abs() <= clip.ceiling);
            assert!(y >= previous, "curve decreased at x={x}: {previous} -> {y}");
            previous = y;
        }

        // Around the knee entry there is no jump and no overshoot.
        let lo = clip.lo;
        let below = safety_clip_sample(lo.next_down(), &clip);
        let at = safety_clip_sample(lo, &clip);
        let above = safety_clip_sample(lo.next_up(), &clip);
        assert!(below <= at && at <= above);
        assert!((above - below).abs() < 1e-5);

        // Huge inputs saturate at the ceiling instead of overflowing.
        let huge = safety_clip_sample(1e30, &clip);
        let neg_huge = safety_clip_sample(-1e30, &clip);
        assert!(huge.is_finite() && huge <= clip.ceiling);
        assert!(neg_huge.is_finite() && neg_huge >= -clip.ceiling);
        assert!(huge >= 0.0 && neg_huge <= 0.0);

        // Denormals below the knee pass through unchanged.
        let tiny = f32::MIN_POSITIVE * 0.5;
        assert_eq!(safety_clip_sample(tiny, &clip).to_bits(), tiny.to_bits());
    }

    #[test]
    fn env_times_identity_matches_legacy_products() {
        let (a, r) = (5.0_f32, 50.0_f32);
        let (fam, frm, sam, srm) = (1.0_f32, 1.0_f32, 4.0_f32, 4.0_f32);
        let times = env_times(a, r, fam, frm, sam, srm, 1.0, 1.0);
        // Bit-identical to the old per-band multiplication order.
        assert_eq!(times[0].to_bits(), (a * fam).to_bits());
        assert_eq!(times[1].to_bits(), (r * frm).to_bits());
        assert_eq!(times[2].to_bits(), (a * sam).to_bits());
        assert_eq!(times[3].to_bits(), (r * srm).to_bits());
    }

    #[test]
    fn env_times_scales_as_specified() {
        let (a, r) = (5.0_f32, 50.0_f32);
        let (fam, frm, sam, srm) = (1.0_f32, 2.0_f32, 4.0_f32, 8.0_f32);
        let t2 = env_times(a, r, fam, frm, sam, srm, 2.0, 1.0);
        assert_eq!(t2, [10.0, 200.0, 40.0, 800.0]);
        let s2 = env_times(a, r, fam, frm, sam, srm, 1.0, 2.0);
        // env_slow_scale touches only slow indices (2,3).
        assert_eq!(s2[0], 5.0);
        assert_eq!(s2[1], 100.0);
        assert_eq!(s2[2], 40.0);
        assert_eq!(s2[3], 800.0);
    }

    #[test]
    fn hard_clip_paths_are_bit_identical_and_safety_off_ignores_curve() {
        let default_clip = ClipParams::default();
        let raw = [
            0.0_f32, 0.25, -0.9, 1.0, -1.0, 1.5, -1.5, 2.0, -2.0, 1e30, -1e30,
        ];

        // safety_clip off with a soft curve configured: output must equal the ±2 backstop only.
        let mut off = base_values();
        off.safety_clip = false;
        off.clip = ClipParams::from_db(true, -12.0, 6.0, -6.0);
        for x in raw {
            assert_eq!(
                finalize_sample(x, 0.0, &off, 1.0).to_bits(),
                x.clamp(-2.0, 2.0).to_bits(),
                "safety off must ignore clip settings at x={x}"
            );
        }

        // safety_clip on, clip_soft false: original clamp(-1, 1) path, bit-exact.
        let mut hard = base_values();
        hard.safety_clip = true;
        hard.clip = default_clip;
        for x in raw {
            assert_eq!(
                finalize_sample(x, 0.0, &hard, 1.0).to_bits(),
                x.clamp(-2.0, 2.0).clamp(-1.0, 1.0).to_bits(),
                "hard path changed at x={x}"
            );
        }

        // safety_clip on, clip_soft true, knee 0: falls back to hard clamp bit-for-bit.
        let mut knee_zero = hard;
        knee_zero.clip = ClipParams::from_db(true, 0.0, 0.0, 0.0);
        assert!(!knee_zero.clip.soft);
        for x in raw {
            assert_eq!(
                finalize_sample(x, 0.0, &knee_zero, 1.0).to_bits(),
                finalize_sample(x, 0.0, &hard, 1.0).to_bits(),
                "zero-knee soft path differs from hard clamp at x={x}"
            );
        }

        // NaN/infinity are sanitized before the nonlinearity even with soft clip on.
        let mut soft = base_values();
        soft.safety_clip = true;
        soft.clip = ClipParams::from_db(true, 0.0, 6.0, 0.0);
        for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let y = finalize_sample(x, 0.0, &soft, 1.0);
            assert!(y.is_finite(), "non-finite output {y} for input {x}");
            assert!(y.abs() <= soft.clip.ceiling);
        }
    }

    #[test]
    fn ramp_is_linear_and_snaps_to_the_endpoints() {
        let step = 0.25;
        assert_eq!(approach(1.0, 0.0, step), 0.75);
        assert_eq!(approach(0.75, 0.0, step), 0.5);
        assert_eq!(approach(0.2, 0.0, step), 0.0);
        assert_eq!(approach(0.0, 1.0, step), 0.25);
        assert_eq!(approach(0.9, 1.0, step), 1.0);
    }

    #[test]
    fn toggling_solo_does_not_click() {
        let sr = 48_000.0;
        let mut processor = ChannelProcessor::new(sr);
        let mut vals = base_values();

        // 100 Hz lives in the low band. Start neutral, then solo mid so the low band
        // fades out; a click would show as a sample-to-sample jump larger than the
        // sine's own slope plus the ramp increment.
        let mut previous = 0.0;
        let mut max_delta: f32 = 0.0;
        for i in 0..4_800 {
            if i == 1_200 {
                vals.solo = [false, true, false];
                processor.set_routing(vals.solo, vals.bypass, sr);
            }
            let x = 0.5 * (std::f32::consts::TAU * 100.0 * i as f32 / sr).sin();
            let (out, _) = processor.process(x, &vals, 0.0);
            if i > 0 {
                max_delta = max_delta.max((out - previous).abs());
            }
            previous = out;
        }

        // Steady-state 100 Hz slope at 0.5 amplitude is ~0.0065/sample; allow generous
        // headroom for the crossover and the 15 ms fade, but reject a hard step.
        assert!(max_delta < 0.02, "max sample-to-sample delta {max_delta}");
        assert_eq!(processor.band_gate, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn mid_side_encode_decode_round_trips_within_one_ulp() {
        fn ordered(bits: u32) -> u32 {
            if bits & 0x8000_0000 != 0 {
                !bits
            } else {
                bits | 0x8000_0000
            }
        }
        fn ulp_distance(a: f32, b: f32) -> u32 {
            ordered(a.to_bits()).abs_diff(ordered(b.to_bits()))
        }

        let mut state = 0x1234_5678_u32;
        for _ in 0..10_000 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let scale = |bits: u32| ((bits >> 8) as f32 / 8_388_608.0) - 1.0;
            let left = scale(state);
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let right = scale(state);

            let (mid, side) = encode_mid_side(left, right);
            let (decoded_left, decoded_right) = decode_mid_side(mid, side);
            assert!(
                ulp_distance(decoded_left, left) <= 1,
                "L round-trip {left} -> {decoded_left} exceeded 1 ulp"
            );
            assert!(
                ulp_distance(decoded_right, right) <= 1,
                "R round-trip {right} -> {decoded_right} exceeded 1 ulp"
            );
        }

        // L == R encodes to exact zero side; M == 0 with S == R decodes back to (-R, R).
        for value in [0.0_f32, 0.25, -0.5, 1.0, -1.0] {
            let (mid, side) = encode_mid_side(value, value);
            assert_eq!(side, 0.0);
            assert_eq!(decode_mid_side(mid, side), (value, value));
            let (mid, side) = encode_mid_side(value, -value);
            assert_eq!(mid, 0.0);
            assert_eq!(decode_mid_side(mid, side), (value, -value));
        }
    }

    #[test]
    fn gain_ramp_reaches_exact_target_in_ceil_10ms_samples() {
        assert_eq!(gain_ramp_samples(48_000.0), 480);
        assert_eq!(gain_ramp_samples(44_100.0), 441);
        assert_eq!(gain_ramp_samples(96_000.0), 960);

        let mut ramp = GainRamp::new(gain_ramp_samples(48_000.0));
        ramp.set_target(1.0);
        assert_eq!(ramp.next(), 1.0, "activation should snap to target");

        ramp.set_target(0.0);
        let mut previous = 1.0_f32;
        for i in 0..479 {
            let value = ramp.next();
            assert!(value < previous, "ramp step {i} did not descend");
            assert!(value > 0.0 || i == 478, "ramp reached zero early at {i}");
            previous = value;
        }
        assert_eq!(ramp.next(), 0.0, "480th sample must snap to exact zero");
        assert_eq!(ramp.next(), 0.0, "settled gain must stay exact zero");

        ramp.set_target(1.0);
        for _ in 0..479 {
            let _ = ramp.next();
        }
        assert_eq!(ramp.next(), 1.0, "up-ramp must snap to exact target");

        // Reversing mid-ramp starts from the current gain without a jump.
        ramp.set_target(0.0);
        for _ in 0..100 {
            let _ = ramp.next();
        }
        let before = ramp.next();
        ramp.set_target(1.0);
        let after = ramp.next();
        assert!(
            (after - before).abs() < 0.01,
            "mid-ramp reversal jumped from {before} to {after}"
        );
    }
}
