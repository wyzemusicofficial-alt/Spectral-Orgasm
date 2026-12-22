use super::biquad::{BiquadCoeffs, BiquadFilter, LinkwitzRileyFilter};

pub struct ThreeBandCrossover {
    low_split: LinkwitzRileyFilter,
    high_split: LinkwitzRileyFilter,
    /// Second-order all-pass on the low band at the high split frequency. The LR4
    /// high-split low + high outputs sum to this all-pass, so applying it to the
    /// low band (which skipped the second split) makes the three-band sum flat.
    low_allpass: BiquadFilter,
    allpass_freq: f32,
    sample_rate: f32,
}

impl ThreeBandCrossover {
    #[must_use]
    pub fn new(sample_rate: f32, low_freq: f32, high_freq: f32) -> Self {
        let low_split = LinkwitzRileyFilter::new(sample_rate, low_freq);
        let high_split = LinkwitzRileyFilter::new(sample_rate, high_freq);
        let mut crossover = Self {
            low_split,
            high_split,
            low_allpass: BiquadFilter::new(),
            allpass_freq: f32::NAN,
            sample_rate,
        };
        crossover.refresh_low_allpass();
        crossover
    }

    fn refresh_low_allpass(&mut self) {
        let freq = self.high_split.effective_frequency();
        // Same >0.1 Hz update rule as the crossover filters.
        let freq_delta = (self.allpass_freq - freq).abs();
        if freq_delta > 0.1 || freq_delta.is_nan() {
            self.allpass_freq = freq;
            let q = std::f32::consts::FRAC_1_SQRT_2;
            self.low_allpass
                .set_coeffs(BiquadCoeffs::allpass(self.sample_rate, freq, q));
        }
    }

    pub fn set_frequencies(&mut self, low_freq: f32, high_freq: f32) {
        self.low_split.set_frequency(low_freq);
        self.high_split.set_frequency(high_freq);
        self.refresh_low_allpass();
    }

    pub fn process(&mut self, input: f32) -> (f32, f32, f32) {
        let (low, rest) = self.low_split.process(input);
        let low = self.low_allpass.process(low);
        let (mid, high) = self.high_split.process(rest);
        (low, mid, high)
    }

    pub fn update_sample_rate(&mut self, sample_rate: f32) {
        self.low_split.update_sample_rate(sample_rate);
        self.high_split.update_sample_rate(sample_rate);
        if (self.sample_rate - sample_rate).abs() > 0.1 {
            self.sample_rate = sample_rate;
            self.refresh_low_allpass();
        }
    }

    pub fn reset(&mut self) {
        self.low_split.reset();
        self.high_split.reset();
        self.low_allpass.reset();
    }
}
