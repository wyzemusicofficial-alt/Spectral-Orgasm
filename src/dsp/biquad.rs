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
