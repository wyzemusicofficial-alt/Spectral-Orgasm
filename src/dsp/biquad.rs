use std::f32::consts::{FRAC_1_SQRT_2, PI};

#[derive(Clone, Copy)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}

impl BiquadCoeffs {
    #[must_use]
    pub fn lowpass(sample_rate: f32, freq: f32, q: f32) -> Self {
        // Guard against invalid parameters
        if !sample_rate.is_finite() || sample_rate <= 0.0 || !freq.is_finite() || freq <= 0.0 {
            return Self::default();
        }

        // Clamp frequency to valid range
        let freq = freq.clamp(1.0, sample_rate * 0.49);
        let q = q.clamp(0.1, 10.0);

        let omega = 2.0 * PI * freq / sample_rate;
        let sin_omega = omega.sin();
        let cos_omega = omega.cos();
        let alpha = sin_omega / (2.0 * q);

        let b0 = (1.0 - cos_omega) / 2.0;
        let b1 = 1.0 - cos_omega;
        let b2 = (1.0 - cos_omega) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_omega;
        let a2 = 1.0 - alpha;

        // Guard against division by zero
        if a0.abs() < 1e-10 {
            return Self::default();
        }

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    #[must_use]
    pub fn highpass(sample_rate: f32, freq: f32, q: f32) -> Self {
        // Guard against invalid parameters
        if !sample_rate.is_finite() || sample_rate <= 0.0 || !freq.is_finite() || freq <= 0.0 {
            return Self::default();
        }

        // Clamp frequency to valid range
        let freq = freq.clamp(1.0, sample_rate * 0.49);
        let q = q.clamp(0.1, 10.0);

        let omega = 2.0 * PI * freq / sample_rate;
        let sin_omega = omega.sin();
        let cos_omega = omega.cos();
        let alpha = sin_omega / (2.0 * q);

        let b0 = f32::midpoint(1.0, cos_omega);
        let b1 = -(1.0 + cos_omega);
        let b2 = f32::midpoint(1.0, cos_omega);
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_omega;
        let a2 = 1.0 - alpha;

        // Guard against division by zero
        if a0.abs() < 1e-10 {
            return Self::default();
        }

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// Second-order RBJ all-pass biquad.
    #[must_use]
    pub fn allpass(sample_rate: f32, freq: f32, q: f32) -> Self {
        // Match the guard and clamping rules of `lowpass`/`highpass`.
        if !sample_rate.is_finite() || sample_rate <= 0.0 || !freq.is_finite() || freq <= 0.0 {
            return Self::default();
        }

        let freq = freq.clamp(1.0, sample_rate * 0.49);
        let q = q.clamp(0.1, 10.0);

        let omega = 2.0 * PI * freq / sample_rate;
        let sin_omega = omega.sin();
        let cos_omega = omega.cos();
        let alpha = sin_omega / (2.0 * q);

        let b0 = 1.0 - alpha;
        let b1 = -2.0 * cos_omega;
        let b2 = 1.0 + alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_omega;
        let a2 = 1.0 - alpha;

        if a0.abs() < 1e-10 {
            return Self::default();
        }

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct BiquadFilter {
    coeffs: BiquadCoeffs,
    z1: f32,
    z2: f32,
}

impl BiquadFilter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        // Direct Form II Transposed implementation
        if !self.z1.is_finite() || !self.z2.is_finite() {
            self.reset();
        }
        let output = self.coeffs.b0 * input + self.z1;
        self.z1 = self.coeffs.b1 * input - self.coeffs.a1 * output + self.z2;
        self.z2 = self.coeffs.b2 * input - self.coeffs.a2 * output;

        // Denormal flushing - prevents CPU performance issues
        let flush_denormal = |v: f32| -> f32 {
            if v.abs() < 1e-20 {
                0.0
            } else {
                v
            }
        };

        self.z1 = flush_denormal(self.z1);
        self.z2 = flush_denormal(self.z2);

        // Safety check
        if output.is_finite() && self.z1.is_finite() && self.z2.is_finite() {
            output
        } else {
            self.reset();
            0.0
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

pub struct LinkwitzRileyFilter {
    lp1: BiquadFilter,
    lp2: BiquadFilter,
    hp1: BiquadFilter,
    hp2: BiquadFilter,
    sample_rate: f32,
    freq: f32,
}

impl LinkwitzRileyFilter {
    #[must_use]
    pub fn new(sample_rate: f32, freq: f32) -> Self {
        let mut filter = Self {
            lp1: BiquadFilter::new(),
            lp2: BiquadFilter::new(),
            hp1: BiquadFilter::new(),
            hp2: BiquadFilter::new(),
            sample_rate,
            freq,
        };
        filter.update_coeffs();
        filter
    }

    fn update_coeffs(&mut self) {
        // Butterworth Q for Linkwitz-Riley alignment
        let q = FRAC_1_SQRT_2; // sqrt(2)/2

        let lp_coeffs = BiquadCoeffs::lowpass(self.sample_rate, self.freq, q);
        let hp_coeffs = BiquadCoeffs::highpass(self.sample_rate, self.freq, q);

        self.lp1.set_coeffs(lp_coeffs);
        self.lp2.set_coeffs(lp_coeffs);
        self.hp1.set_coeffs(hp_coeffs);
        self.hp2.set_coeffs(hp_coeffs);
    }

    /// Effective cutoff after the frequency/sample-rate safeguards, matching the
    /// value the LP/HP coefficient builders use.
    #[must_use]
    pub fn effective_frequency(&self) -> f32 {
        if !self.sample_rate.is_finite() || self.sample_rate <= 0.0 {
            return 0.0;
        }
        if !self.freq.is_finite() || self.freq <= 0.0 {
            return 0.0;
        }
        self.freq.clamp(1.0, self.sample_rate * 0.49)
    }

    pub fn set_frequency(&mut self, freq: f32) {
        // Only update if frequency changed significantly
        if (self.freq - freq).abs() > 0.1 {
            self.freq = freq.clamp(20.0, self.sample_rate * 0.45);
            self.update_coeffs();
        }
    }

    pub fn update_sample_rate(&mut self, sample_rate: f32) {
        if (self.sample_rate - sample_rate).abs() > 0.1 {
            self.sample_rate = sample_rate;
            self.freq = self.freq.clamp(20.0, self.sample_rate * 0.45);
            self.update_coeffs();
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> (f32, f32) {
        // 4th-order Linkwitz-Riley: cascade two 2nd-order Butterworth filters
        let low = self.lp2.process(self.lp1.process(input));
        let high = self.hp2.process(self.hp1.process(input));
        (low, high)
    }

    pub fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linkwitz_riley_flat_response() {
        let mut lr = LinkwitzRileyFilter::new(44100.0, 1000.0);

        // Test that low + high approximately equals input at crossover
        let input = 1.0;
        let (low, high) = lr.process(input);
        let sum = low + high;

        // Allow some tolerance due to phase shift
        assert!((sum - input).abs() < 0.5);
    }

    #[test]
    fn allpass_matches_lr4_low_plus_high_sum() {
        fn eval(coeffs: BiquadCoeffs, omega: f64) -> (f64, f64) {
            // Return (re, im) of H(e^jw) using the f32 coefficients as stored.
            let b0 = f64::from(coeffs.b0);
            let b1 = f64::from(coeffs.b1);
            let b2 = f64::from(coeffs.b2);
            let a1 = f64::from(coeffs.a1);
            let a2 = f64::from(coeffs.a2);
            let (sin1, cos1) = omega.sin_cos();
            let (sin2, cos2) = (2.0 * omega).sin_cos();
            let num_re = b0 + b1 * cos1 + b2 * cos2;
            let num_im = -(b1 * sin1 + b2 * sin2);
            let den_re = 1.0 + a1 * cos1 + a2 * cos2;
            let den_im = -(a1 * sin1 + a2 * sin2);
            let den2 = den_re * den_re + den_im * den_im;
            (
                (num_re * den_re + num_im * den_im) / den2,
                (num_im * den_re - num_re * den_im) / den2,
            )
        }
        fn mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
            (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
        }

        let q = 1.0 / 2.0_f32.sqrt();
        let sr = 48_000.0_f32;
        let mut worst_db = 0.0_f64;
        let mut worst_phase = 0.0_f64;
        for &freq in &[1000.0_f32, 4000.0, 15960.0, 16000.0] {
            let lp = BiquadCoeffs::lowpass(sr, freq, q);
            let hp = BiquadCoeffs::highpass(sr, freq, q);
            let ap = BiquadCoeffs::allpass(sr, freq, q);
            for tone in (20..=20_000).step_by(17) {
                let omega = 2.0 * std::f64::consts::PI * f64::from(tone) / f64::from(sr);
                let lp2 = mul(eval(lp, omega), eval(lp, omega));
                let hp2 = mul(eval(hp, omega), eval(hp, omega));
                let sum = (lp2.0 + hp2.0, lp2.1 + hp2.1);
                let all = eval(ap, omega);
                let sum_mag = sum.0.hypot(sum.1);
                let all_mag = all.0.hypot(all.1);
                // |sum / all| in dB (all-pass magnitude is 1).
                let db = 20.0 * (sum_mag / all_mag).log10();
                worst_db = worst_db.max(db.abs());
                let phase_sum = sum.1.atan2(sum.0);
                let phase_all = all.1.atan2(all.0);
                let mut diff = (phase_sum - phase_all).abs();
                if diff > std::f64::consts::PI {
                    diff = 2.0 * std::f64::consts::PI - diff;
                }
                worst_phase = worst_phase.max(diff);
            }
        }
        eprintln!(
            "LR4 sum vs allpass: worst magnitude {worst_db:.6} dB, worst phase {:.6} rad",
            worst_phase
        );
        assert!(worst_db <= 0.001, "magnitude mismatch {worst_db} dB");
        assert!(worst_phase <= 0.01, "phase mismatch {worst_phase} rad");
    }

    #[test]
    fn test_biquad_stability() {
        let mut filter = BiquadFilter::new();
        let coeffs = BiquadCoeffs::lowpass(44100.0, 1000.0, 0.707);
        filter.set_coeffs(coeffs);

        // Process many samples - filter should remain stable
        for _ in 0..10000 {
            let output = filter.process(1.0);
            assert!(output.is_finite());
        }
    }
}
