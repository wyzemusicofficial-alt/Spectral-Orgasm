use super::band::{BandState, BANDS, HIGH, LOW, MID};
use super::crossover::ThreeBandCrossover;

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

    // Flags
    pub web_mode: bool,
    pub delta: bool,
    pub safety_clip: bool,
    pub dc_blocker: bool,

    // Per-band audition routing. All false = shaped output, unchanged.
    pub solo: [bool; 3],
    pub bypass: [bool; 3],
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
    ) {
        for (state, values) in self.bands.iter_mut().zip(bands) {
            state.apply_block(values, base_attack_ms, base_release_ms);
        }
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

        // Crossover
        let (low, mid, high) = self.crossover.process(dry);
        // Raw band reference captured before shaping, band gain, Web or audition.
        let reference = low + mid + high;
        let band_inputs = [low, mid, high];

        // Transient Shaping
        let mut p: [f32; BANDS] = std::array::from_fn(|band| {
            let values = &vals.bands[band];
            self.bands[band]
                .trans
                .process(band_inputs[band], values.attack, values.sustain)
                * values.gain
        });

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
    input_gain_ramp: GainRamp,
    output_gain_ramp: GainRamp,
}

impl SpectralProcessor {
    pub fn new(sr: f32) -> Self {
        let ramp_samples = gain_ramp_samples(sr);
        let mut p = Self {
            left: ChannelProcessor::new(sr),
            right: ChannelProcessor::new(sr),
            sample_rate: sr,
            dc_coeff: 0.0,
            input_gain_ramp: GainRamp::new(ramp_samples),
            output_gain_ramp: GainRamp::new(ramp_samples),
        };
        p.update_sample_rate(sr);
        p
    }

    pub fn update_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        // Calculate DC blocker coefficient for ~20Hz cutoff
        let fc = 20.0;
        self.dc_coeff = 1.0 - (std::f32::consts::TAU * fc / sr);
        let ramp_samples = gain_ramp_samples(sr);
        // Activation/rate setup snaps gains to their targets instead of ramping.
        self.input_gain_ramp.configure(ramp_samples);
        self.output_gain_ramp.configure(ramp_samples);

        // Propagate to all DSP blocks so coeffs track the new rate
        self.left.crossover.update_sample_rate(sr);
        self.right.crossover.update_sample_rate(sr);

        for ch in [&mut self.left, &mut self.right] {
            for band in &mut ch.bands {
                band.update_sample_rate(sr);
            }
            ch.routing_step = routing_step(sr);
            ch.web_step = web_fade_step(sr);
            // Activation/reset snaps Web to its current target instead of fading.
            ch.web_primed = false;
        }
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.input_gain_ramp.reset();
        self.output_gain_ramp.reset();
    }

    pub fn prepare_block(&mut self, vals: &ProcessingValues) {
        self.input_gain_ramp.set_target(vals.input_gain);
        self.output_gain_ramp.set_target(vals.output_gain);

        // Update Crossover
        self.left
            .crossover
            .set_frequencies(vals.low_freq, vals.high_freq);
        self.right
            .crossover
            .set_frequencies(vals.low_freq, vals.high_freq);

        self.left
            .set_routing(vals.solo, vals.bypass, self.sample_rate);
        self.right
            .set_routing(vals.solo, vals.bypass, self.sample_rate);

        for ch in [&mut self.left, &mut self.right] {
            ch.apply_block(&vals.bands, vals.env_attack_ms, vals.env_release_ms);
        }
    }

    pub fn process_stereo_sample(
        &mut self,
        l_in: f32,
        r_in: f32,
        vals: &ProcessingValues,
    ) -> (f32, f32) {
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
            finalize_sample(wet_l, dry_l, vals, output_gain),
            finalize_sample(wet_r, dry_r, vals, output_gain),
        )
    }

    pub fn process_mono_sample(&mut self, input: f32, vals: &ProcessingValues) -> f32 {
        let input_gain = self.input_gain_ramp.next();
        let (wet, dry) = self
            .left
            .process_with_input_gain(input, vals, self.dc_coeff, input_gain);

        let output_gain = self.output_gain_ramp.next();
        finalize_sample(wet, dry, vals, output_gain)
    }
}

/// Final per-sample output stage shared by the mono and stereo paths: Delta/Mix
/// crossfade, output gain, non-finite guard, optional Safety Clip and the ±2.0 ceiling.
/// The caller advances the output-gain ramp once per frame.
#[inline]
fn finalize_sample(wet: f32, dry: f32, vals: &ProcessingValues, output_gain: f32) -> f32 {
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
        out = out.clamp(-1.0, 1.0);
    }

    out.clamp(-2.0, 2.0)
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
            web_mode: false,
            delta: false,
            safety_clip: false,
            dc_blocker: false,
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
