fn db_to_gain(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

pub struct EnvelopeFollower {
    attack_coeff: f32,
    release_coeff: f32,
    envelope: f32,
    sample_rate: f32,
    attack_time_ms: f32,
    release_time_ms: f32,
}

impl EnvelopeFollower {
    #[must_use]
    pub fn new(sample_rate: f32, attack_time_ms: f32, release_time_ms: f32) -> Self {
        let mut follower = Self {
            attack_coeff: 0.0,
            release_coeff: 0.0,
            envelope: 0.0,
            sample_rate,
            attack_time_ms,
            release_time_ms,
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
            self.attack_coeff
        } else {
            self.release_coeff
        };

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
        }
    }

    pub fn update_sample_rate(&mut self, sample_rate: f32) {
        self.fast_envelope.update_sample_rate(sample_rate);
        self.slow_envelope.update_sample_rate(sample_rate);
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
            return 0.0;
        }

        // Keep envelopes decaying during silence so the first transient after silence is correct.
        if input.abs() < 1e-10 {
            // Still tick envelopes with zero to let them decay.
            let _ = self.fast_envelope.process(0.0);
            let _ = self.slow_envelope.process(0.0);
            return input;
        }

        let fast_env = self.fast_envelope.process(input);
        let slow_env = self.slow_envelope.process(input);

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

        let output = input * total_gain;

        // Final safety check
        if !output.is_finite() {
            0.0
        } else {
            output.clamp(-10.0, 10.0)
        }
    }

    pub fn reset(&mut self) {
        self.fast_envelope.reset();
        self.slow_envelope.reset();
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
}
