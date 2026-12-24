fn db_to_gain(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

pub struct EnvelopeFollower {
    attack_coeff: f32,
    release_coeff: f32,
    /// Linear fall-back step per sample (1/N) used to derive the blended pole coefficient.
    attack_step: f32,
    release_step: f32,
    /// Pole coefficient actually used in `process`. At `curve == 0.0` these equal the raw
    /// exponential coefficients bit-for-bit; for `curve > 0` they blend toward `1 - 1/N`.
    attack_eff: f32,
    release_eff: f32,
    envelope: f32,
    sample_rate: f32,
    attack_time_ms: f32,
    release_time_ms: f32,
    /// 0.0 = exponential one-pole (original, bit-identical path), 1.0 = linear slew.
    curve: f32,
}

impl EnvelopeFollower {
    #[must_use]
    pub fn new(sample_rate: f32, attack_time_ms: f32, release_time_ms: f32) -> Self {
        let mut follower = Self {
            attack_coeff: 0.0,
            release_coeff: 0.0,
            attack_step: 1.0,
            release_step: 1.0,
            attack_eff: 0.0,
            release_eff: 0.0,
            envelope: 0.0,
            sample_rate,
            attack_time_ms,
            release_time_ms,
            curve: 0.0,
        };
        follower.update_coeffs();
        follower
    }

    fn update_coeffs(&mut self) {
        // Ensure we don't get invalid coefficients
        let attack_samples = (self.attack_time_ms * 0.001 * self.sample_rate).max(1.0);
        let release_samples = (self.release_time_ms * 0.001 * self.sample_rate).max(1.0);

        self.attack_coeff = (-1.0 / attack_samples).exp();
        self.release_coeff = (-1.0 / release_samples).exp();
        // Linear-slew step per sample for the requested time constant (1/N).
        self.attack_step = 1.0 / attack_samples;
        self.release_step = 1.0 / release_samples;
        self.update_effective_coeffs();
    }

    /// Derive the pole coefficients from the exponential coefficients and the curve.
    ///
    /// One-pole smoothing is `env' = x + coeff * (env - x)`, i.e. step `1 - coeff`. The curve
    /// blends that step between the exponential `1 - coeff` and the linear-slew `1/N`:
    /// `step = (1 - coeff) + curve * (1/N - (1 - coeff))`, so the equivalent pole
    /// coefficient is `coeff + curve * ((1 - 1/N) - coeff)`. At `curve == 0.0` the raw
    /// coefficient is kept verbatim so the default follower stays bit-identical.
    fn update_effective_coeffs(&mut self) {
        if self.curve == 0.0 {
            self.attack_eff = self.attack_coeff;
            self.release_eff = self.release_coeff;
        } else {
            self.attack_eff =
                self.attack_coeff + self.curve * ((1.0 - self.attack_step) - self.attack_coeff);
            self.release_eff =
                self.release_coeff + self.curve * ((1.0 - self.release_step) - self.release_coeff);
        }
    }

    pub fn set_curve(&mut self, curve: f32) {
        let clamped = if curve.is_finite() {
            curve.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if clamped != self.curve {
            self.curve = clamped;
            self.update_effective_coeffs();
        }
    }

    pub fn set_times(&mut self, attack_time_ms: f32, release_time_ms: f32) {
        if (self.attack_time_ms - attack_time_ms).abs() > 0.001
            || (self.release_time_ms - release_time_ms).abs() > 0.001
        {
            self.attack_time_ms = attack_time_ms.max(0.01); // Minimum 0.01ms
            self.release_time_ms = release_time_ms.max(1.0); // Minimum 1ms
            self.update_coeffs();
        }
    }

    pub fn update_sample_rate(&mut self, sample_rate: f32) {
        if (self.sample_rate - sample_rate).abs() > 0.1 {
            self.sample_rate = sample_rate;
            self.update_coeffs();
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        // Non-finite input is treated as silence so it cannot poison the envelope.
        let input_abs = if input.is_finite() { input.abs() } else { 0.0 };
        if !self.envelope.is_finite() {
            self.envelope = 0.0;
        }

        let coeff = if input_abs > self.envelope {
            self.attack_eff
        } else {
            self.release_eff
        };

        // Branch-free: the exponential one-pole (curve == 0) and the curved follower share
        // this single expression through the precomputed effective pole coefficient.
        let mut envelope = input_abs + coeff * (self.envelope - input_abs);
        if !envelope.is_finite() {
            envelope = 0.0;
        }

        // Safety: clamp envelope to prevent extreme values
        self.envelope = envelope.clamp(0.0, 10.0);
        self.envelope
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
    }
}

/// Level reduction at full Pump, as a linear depth: 1 - 10^(-18 dB / 20).
const PUMP_MAX_DEPTH: f32 = 0.874;
/// How strongly the measured dip is driven towards full depth.
const PUMP_DRIVE: f32 = 2.0;
/// Smoothing of the dip, so it opens and closes without clicks.
const PUMP_SMOOTH_MS: f32 = 8.0;

pub struct TransientProcessor {
    fast_envelope: EnvelopeFollower,
    slow_envelope: EnvelopeFollower,
    // Cached dB→linear conversions. attack_db/sustain_db are block-stable params, so
    // recomputing powf per sample was pure overhead (12 powf/stereo-sample before this).
    // Cache starts consistent with 0.0 dB = 1.0 linear.
    cached_attack_db: f32,
    cached_sustain_db: f32,
    attack_gain: f32,
    sustain_gain: f32,
    /// Remembers how transient the signal just was.
    pump_hold: EnvelopeFollower,
    /// The smoothed dip that follows a transient, 0..1.
    pump_dip: EnvelopeFollower,
    /// 0 = Pump off.
    pump_depth: f32,
}

impl TransientProcessor {
    /// Create a new TransientProcessor with explicit envelope times per band.
    ///
    /// # Arguments
    /// * `sample_rate` - Audio sample rate in Hz
    /// * `fast_attack_ms` - Fast envelope attack time (transient detection)
    /// * `fast_release_ms` - Fast envelope release time
    /// * `slow_attack_ms` - Slow envelope attack time (sustain detection)
    /// * `slow_release_ms` - Slow envelope release time
    #[must_use]
    pub fn new(
        sample_rate: f32,
        fast_attack_ms: f32,
        fast_release_ms: f32,
        slow_attack_ms: f32,
        slow_release_ms: f32,
    ) -> Self {
        Self {
            fast_envelope: EnvelopeFollower::new(sample_rate, fast_attack_ms, fast_release_ms),
            slow_envelope: EnvelopeFollower::new(sample_rate, slow_attack_ms, slow_release_ms),
            cached_attack_db: 0.0,
            cached_sustain_db: 0.0,
            attack_gain: 1.0,
            sustain_gain: 1.0,
            pump_hold: EnvelopeFollower::new(sample_rate, 0.01, slow_release_ms * 0.5),
            pump_dip: EnvelopeFollower::new(sample_rate, PUMP_SMOOTH_MS, PUMP_SMOOTH_MS),
            pump_depth: 0.0,
        }
    }

    pub fn update_sample_rate(&mut self, sample_rate: f32) {
        self.fast_envelope.update_sample_rate(sample_rate);
        self.slow_envelope.update_sample_rate(sample_rate);
        self.pump_hold.update_sample_rate(sample_rate);
        self.pump_dip.update_sample_rate(sample_rate);
    }

    /// Update envelope times directly (for per-band configuration)
    pub fn set_envelope_times(
        &mut self,
        fast_attack_ms: f32,
        fast_release_ms: f32,
        slow_attack_ms: f32,
        slow_release_ms: f32,
    ) {
        self.fast_envelope
            .set_times(fast_attack_ms, fast_release_ms);
        self.slow_envelope
            .set_times(slow_attack_ms, slow_release_ms);
        self.pump_hold.set_times(0.01, slow_release_ms * 0.5);
    }

    /// Set how far the level dips just after a transient, 0.0 (off) to 1.0.
    pub fn set_pump(&mut self, amount: f32) {
        self.pump_depth = amount.clamp(0.0, 1.0) * PUMP_MAX_DEPTH;
    }

    /// Set the global follower shape (0.0 = exponential, 1.0 = linear). Forwarded to both.
    pub fn set_curve(&mut self, curve: f32) {
        self.fast_envelope.set_curve(curve);
        self.slow_envelope.set_curve(curve);
    }

    /// Legacy method for backward compatibility - scales slow envelope to 4x fast
    pub fn set_times(&mut self, attack_time_ms: f32, release_time_ms: f32) {
        self.fast_envelope
            .set_times(attack_time_ms.max(0.1), release_time_ms);
        self.slow_envelope.set_times(
            (attack_time_ms * 4.0).max(5.0),
            (release_time_ms * 4.0).max(20.0),
        );
    }

    #[inline]
    pub fn process(&mut self, input: f32, attack_db: f32, sustain_db: f32) -> f32 {
        // Reject non-finite input: tick both envelopes with zero so they decay instead
        // of latching NaN, and contribute silence for this sample.
        if !input.is_finite() {
            let _ = self.fast_envelope.process(0.0);
            let _ = self.slow_envelope.process(0.0);
            let _ = self.pump_gain(0.0);
            return 0.0;
        }

        // Keep envelopes decaying during silence so the first transient after silence is correct.
        if input.abs() < 1e-10 {
            // Still tick envelopes with zero to let them decay.
            let _ = self.fast_envelope.process(0.0);
            let _ = self.slow_envelope.process(0.0);
            let _ = self.pump_gain(0.0);
            return input;
        }

        let fast_env = self.fast_envelope.process(input);
        let slow_env = self.slow_envelope.process(input);
        self.apply_detected_gain(input, fast_env, slow_env, attack_db, sustain_db)
    }

    /// Linked-detection variant of [`Self::process`]. The channel's own followers still
    /// track `input`; the gain is computed from the blended envelopes
    /// `(1 - link) * own + link * mid`. At `link == 0.0` this is bit-identical to
    /// [`Self::process`].
    #[inline]
    pub fn process_linked(
        &mut self,
        input: f32,
        mid_fast_env: f32,
        mid_slow_env: f32,
        link: f32,
        attack_db: f32,
        sustain_db: f32,
    ) -> f32 {
        if !input.is_finite() {
            let _ = self.fast_envelope.process(0.0);
            let _ = self.slow_envelope.process(0.0);
            let _ = self.pump_gain(0.0);
            return 0.0;
        }
        if input.abs() < 1e-10 {
            let _ = self.fast_envelope.process(0.0);
            let _ = self.slow_envelope.process(0.0);
            let _ = self.pump_gain(0.0);
            return input;
        }

        let own_fast = self.fast_envelope.process(input);
        let own_slow = self.slow_envelope.process(input);
        let (fast_env, slow_env) = if link == 0.0 {
            (own_fast, own_slow)
        } else {
            let own_weight = 1.0 - link;
            (
                own_weight * own_fast + link * mid_fast_env,
                own_weight * own_slow + link * mid_slow_env,
            )
        };
        self.apply_detected_gain(input, fast_env, slow_env, attack_db, sustain_db)
    }

    #[inline]
    fn apply_detected_gain(
        &mut self,
        input: f32,
        fast_env: f32,
        slow_env: f32,
        attack_db: f32,
        sustain_db: f32,
    ) -> f32 {
        // Calculate transient detection
        // Difference between fast and slow envelopes indicates transient content
        let diff = (fast_env - slow_env).max(0.0);

        // Calculate transient ratio (0 = pure sustain, 1 = pure transient)
        let total_level = fast_env.max(1e-6);
        let transient_ratio = (diff / total_level).clamp(0.0, 1.0);
        let sustain_ratio = 1.0 - transient_ratio;

        // Convert dB gains to linear — cached: the dB values are block-stable params,
        // and this skips powf entirely when unchanged (bit-identical result either way).
        let attack_gain = if attack_db == self.cached_attack_db {
            self.attack_gain
        } else {
            let gain = db_to_gain(attack_db);
            self.cached_attack_db = attack_db;
            self.attack_gain = gain;
            gain
        };
        let sustain_gain = if sustain_db == self.cached_sustain_db {
            self.sustain_gain
        } else {
            let gain = db_to_gain(sustain_db);
            self.cached_sustain_db = sustain_db;
            self.sustain_gain = gain;
            gain
        };

        // Apply independent gains to transient and sustain portions
        // This approach gives intuitive control:
        // - attack_db affects only the transient part
        // - sustain_db affects only the sustain part
        let transient_gain_factor = 1.0 + (attack_gain - 1.0) * transient_ratio;
        let sustain_gain_factor = 1.0 + (sustain_gain - 1.0) * sustain_ratio;

        // Combine the gain factors — allow full ±24 dB range (~0.063..15.8), a bit extended.
        let total_gain = (transient_gain_factor * sustain_gain_factor).clamp(0.06, 16.0);

        let output = input * total_gain * self.pump_gain(transient_ratio);

        // Final safety check
        if !output.is_finite() {
            0.0
        } else {
            output.clamp(-10.0, 10.0)
        }
    }

    /// Gain of the dip after a transient. `transient_ratio` is how transient the signal is
    /// now; the dip is how far that has fallen from what it just was.
    #[inline]
    fn pump_gain(&mut self, transient_ratio: f32) -> f32 {
        let held = self.pump_hold.process(transient_ratio);
        let dip = self.pump_dip.process((held - transient_ratio).max(0.0));
        1.0 - self.pump_depth * (dip * PUMP_DRIVE).min(1.0)
    }

    pub fn reset(&mut self) {
        self.fast_envelope.reset();
        self.slow_envelope.reset();
        self.pump_hold.reset();
        self.pump_dip.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_envelope_follower() {
        let mut env = EnvelopeFollower::new(44100.0, 1.0, 50.0);

        // Process impulse
        let result = env.process(1.0);
        assert!(result > 0.0 && result <= 1.0);

        // Envelope should decay
        let result2 = env.process(0.0);
        assert!(result2 < result);
    }

    #[test]
    fn envelope_rejects_non_finite_input() {
        let mut env = EnvelopeFollower::new(48_000.0, 5.0, 50.0);
        let poisoned = env.process(f32::NAN);
        assert!(poisoned.is_finite(), "NaN input produced {poisoned}");
        let recovered = env.process(0.5);
        assert!(
            recovered.is_finite() && recovered > 0.0,
            "envelope stayed broken after NaN: {recovered}"
        );
    }

    #[test]
    fn test_transient_processor() {
        // Use defaults matching legacy behavior: fast=5/50ms, slow=20/200ms
        let mut proc = TransientProcessor::new(44100.0, 5.0, 50.0, 20.0, 200.0);

        // Test silence
        assert_eq!(proc.process(0.0, 0.0, 0.0), 0.0);

        // Test attack boost
        let boosted = proc.process(1.0, 6.0, 0.0);
        assert!(boosted.abs() > 0.9); // Should be close to or above input
    }

    #[test]
    fn follower_step_response_reaches_63_percent_for_curve_0_and_1() {
        let sr = 48_000.0_f32;
        let attack_ms = 10.0_f32;
        let expected = 1.0 - (-1.0_f32).exp(); // ~0.63212055
        let n = (attack_ms * 0.001 * sr).round() as usize;

        for curve in [0.0_f32, 1.0_f32] {
            let mut env = EnvelopeFollower::new(sr, attack_ms, 100.0);
            env.set_curve(curve);
            let mut last = 0.0_f32;
            for _ in 0..n {
                last = env.process(1.0);
            }
            assert!(
                (last - expected).abs() < 0.03,
                "curve {curve}: got {last} after {n} samples, expected ~{expected}"
            );
        }
    }

    #[test]
    fn curve_zero_is_bit_identical_to_original_expression() {
        let sr = 48_000.0_f32;
        let mut a = EnvelopeFollower::new(sr, 5.0, 50.0);
        let mut b = EnvelopeFollower::new(sr, 5.0, 50.0);
        b.set_curve(0.0);

        let mut state: u32 = 0x1234_5678;
        for i in 0..1024 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = ((state >> 8) as f32 / 16_777_216.0 - 0.5) * 2.0;
            // include a few silence/impulse cases
            let x = if i % 200 == 0 {
                1.0
            } else if i % 113 == 0 {
                0.0
            } else {
                x
            };
            let ya = a.process(x);
            let yb = b.process(x);
            assert_eq!(ya.to_bits(), yb.to_bits(), "mismatch at sample {i}, x={x}");
        }
    }

    #[test]
    fn curve_one_differs_from_exponential_and_stays_bounded() {
        let sr = 48_000.0_f32;
        let mut exp = EnvelopeFollower::new(sr, 5.0, 50.0);
        let mut lin = EnvelopeFollower::new(sr, 5.0, 50.0);
        lin.set_curve(1.0);

        let mut diff_seen = false;
        let mut state: u32 = 0xC0FF_EE01;
        for _ in 0..2048 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = ((state >> 8) as f32 / 16_777_216.0 - 0.5) * 2.0;
            let ye = exp.process(x);
            let yl = lin.process(x);
            assert!(ye.is_finite() && yl.is_finite());
            assert!((0.0..=10.0).contains(&ye));
            assert!((0.0..=10.0).contains(&yl));
            if ye.to_bits() != yl.to_bits() {
                diff_seen = true;
            }
        }
        assert!(diff_seen, "curve=1.0 should produce a different trajectory");
    }

    #[test]
    fn effective_coefficients_match_curve_law() {
        let sr = 48_000.0_f32;
        let mut f = EnvelopeFollower::new(sr, 5.0, 50.0);
        // curve 0: effective coefficients are the raw exponential coefficients, bit-for-bit.
        assert_eq!(f.attack_eff.to_bits(), f.attack_coeff.to_bits());
        assert_eq!(f.release_eff.to_bits(), f.release_coeff.to_bits());

        // curve 1: the effective pole coefficient corresponds to a linear step of 1/N.
        f.set_curve(1.0);
        assert!((f.attack_eff - (1.0 - f.attack_step)).abs() < 1e-6);
        assert!((f.release_eff - (1.0 - f.release_step)).abs() < 1e-6);

        // Returning to curve 0 restores the exact raw coefficients.
        f.set_curve(0.0);
        assert_eq!(f.attack_eff.to_bits(), f.attack_coeff.to_bits());
        assert_eq!(f.release_eff.to_bits(), f.release_coeff.to_bits());

        // Non-finite curve falls back to 0.0; out-of-range clamps to 0..1.
        f.set_curve(f32::NAN);
        assert_eq!(f.curve, 0.0);
        f.set_curve(2.0);
        assert_eq!(f.curve, 1.0);
        f.set_curve(-1.0);
        assert_eq!(f.curve, 0.0);
    }

    #[test]
    fn transient_processor_set_curve_forwards() {
        let sr = 48_000.0_f32;
        let mut p0 = TransientProcessor::new(sr, 5.0, 50.0, 20.0, 200.0);
        let mut p1 = TransientProcessor::new(sr, 5.0, 50.0, 20.0, 200.0);
        p1.set_curve(1.0);
        let mut diff = false;
        for i in 0..512 {
            let x = if i < 10 { 1.0 } else { 0.2 };
            // Non-neutral gains so envelope shape affects output.
            let a = p0.process(x, 12.0, -12.0);
            let b = p1.process(x, 12.0, -12.0);
            assert!(a.is_finite() && b.is_finite());
            if a.to_bits() != b.to_bits() {
                diff = true;
            }
        }
        assert!(diff, "curve should affect shaped output");
    }
}
