// src/dsp/combfilter.rs
// Comb filter for spectral effects

const MAX_DELAY_MS: f32 = 50.0;
// Enough for 192 kHz (50 ms = 9600 samples) + headroom; also covers 44.1/48/88.2/96 kHz.
const MAX_DELAY_SAMPLES: usize = 10_000;

pub struct CombFilter {
    buffer: Vec<f32>,
    write_pos: usize,
    sample_rate: f32,
    delay_samples: usize,
    feedback: f32,
    mix: f32,
}

impl CombFilter {
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            buffer: vec![0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            sample_rate,
            delay_samples: Self::ms_to_samples(5.0, sample_rate),
            feedback: 0.5,
            mix: 0.5,
        }
    }

    fn ms_to_samples(delay_ms: f32, sample_rate: f32) -> usize {
        let samples = (delay_ms * 0.001 * sample_rate) as usize;
        samples.clamp(1, MAX_DELAY_SAMPLES - 1)
    }

    pub fn set_delay_ms(&mut self, delay_ms: f32) {
        let delay_ms = delay_ms.clamp(0.1, MAX_DELAY_MS);
        self.delay_samples = Self::ms_to_samples(delay_ms, self.sample_rate);
    }

    pub fn set_feedback(&mut self, feedback: f32) {
        // Clamp feedback to prevent runaway
        self.feedback = feedback.clamp(-0.95, 0.95);
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn update_sample_rate(&mut self, sample_rate: f32) {
        if (self.sample_rate - sample_rate).abs() > 0.1 {
            // Preserve delay time in ms, not sample count.
            let current_delay_ms = (self.delay_samples as f32 / self.sample_rate) * 1000.0;
            self.sample_rate = sample_rate;
            self.delay_samples = Self::ms_to_samples(current_delay_ms, sample_rate);
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        // Calculate read position
        let read_pos = if self.write_pos >= self.delay_samples {
            self.write_pos - self.delay_samples
        } else {
            self.buffer.len() + self.write_pos - self.delay_samples
        };

        // Read delayed sample
        let delayed = self.buffer[read_pos];

        // Calculate output with feedback
        let output = input + delayed * self.feedback;

        // Safety check
        let output = if output.is_finite() {
            output.clamp(-10.0, 10.0)
        } else {
            0.0
        };

        // Write to buffer
        self.buffer[self.write_pos] = output;

        // Increment write position with wrap — branch instead of modulo with a
        // runtime divisor (integer division per sample per comb).
        self.write_pos += 1;
        if self.write_pos >= self.buffer.len() {
            self.write_pos = 0;
        }

        // Mix dry and wet
        input * (1.0 - self.mix) + output * self.mix
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }
}

impl Default for CombFilter {
    fn default() -> Self {
        Self::new(44100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_comb_filter_basic() {
        let mut comb = CombFilter::new(44100.0);
        comb.set_delay_ms(1.0);
        comb.set_feedback(0.5);
        comb.set_mix(1.0);

        // Process impulse
        let output = comb.process(1.0);
        assert!(output.is_finite());
    }

    #[test]
    fn test_no_runaway() {
        let mut comb = CombFilter::new(44100.0);
        comb.set_delay_ms(1.0);
        comb.set_feedback(0.9);
        comb.set_mix(1.0);

        // Process many samples - should not blow up
        for _ in 0..10000 {
            let output = comb.process(1.0);
            assert!(output.abs() < 20.0);
        }
    }
}
