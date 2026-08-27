use super::biquad::LinkwitzRileyFilter;

pub struct ThreeBandCrossover {
    low_split: LinkwitzRileyFilter,
    high_split: LinkwitzRileyFilter,
}

impl ThreeBandCrossover {
    #[must_use]
    pub fn new(sample_rate: f32, low_freq: f32, high_freq: f32) -> Self {
        Self {
            low_split: LinkwitzRileyFilter::new(sample_rate, low_freq),
            high_split: LinkwitzRileyFilter::new(sample_rate, high_freq),
        }
    }

    pub fn set_frequencies(&mut self, low_freq: f32, high_freq: f32) {
        self.low_split.set_frequency(low_freq);
        self.high_split.set_frequency(high_freq);
    }

    pub fn process(&mut self, input: f32) -> (f32, f32, f32) {
        let (low, rest) = self.low_split.process(input);
        let (mid, high) = self.high_split.process(rest);
        (low, mid, high)
    }

    pub fn update_sample_rate(&mut self, sample_rate: f32) {
        self.low_split.update_sample_rate(sample_rate);
        self.high_split.update_sample_rate(sample_rate);
    }

    pub fn reset(&mut self) {
        self.low_split.reset();
        self.high_split.reset();
    }
}
