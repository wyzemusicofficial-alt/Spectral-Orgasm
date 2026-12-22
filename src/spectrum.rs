// src/spectrum.rs
// Lock-free, GUI-thread spectrum analysis.
//
// Audio thread -> rtrb ring buffer (non-blocking push) -> GUI thread (this module)
// drains the buffer and runs a realfft forward transform, producing a dB spectrum
// rendered elsewhere with native egui primitives. The audio thread never touches
// FFT or rendering.

use num_complex::Complex;
use realfft::RealFftPlanner;
use realfft::RealToComplex;
use rtrb::Consumer;
use std::f32::consts::PI;

const FFT_SIZE: usize = 2048;
/// Usable magnitude bins (first half of the real FFT, excluding the Nyquist mirror).
const BIN_COUNT: usize = FFT_SIZE / 2; // 1024

pub struct SpectrumAnalyzer {
    consumer: Consumer<f32>,
    fft: std::sync::Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    /// Fixed ring of the most recent mono-mix samples. The oldest sample lives at
    /// `write_pos`; nothing is ever shifted or reallocated.
    sample_buffer: [f32; FFT_SIZE],
    write_pos: usize,
    filled: usize,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    /// Latest spectrum in dB, clamped to [-80, 12].
    pub db_bins: Vec<f32>,
}

impl SpectrumAnalyzer {
    pub fn new(consumer: Consumer<f32>) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);

        // Hann window (matches the reference implementation).
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos()))
            .collect();

        let input = fft.make_input_vec();
        let output = fft.make_output_vec();

        Self {
            consumer,
            fft,
            window,
            sample_buffer: [0.0; FFT_SIZE],
            write_pos: 0,
            filled: 0,
            input,
            output,
            db_bins: vec![-80.0; BIN_COUNT],
        }
    }

    /// Drain the lock-free ring buffer and recompute the dB spectrum.
    ///
    /// **Must be called from the GUI thread only** (never the audio thread).
    pub fn process_fft(&mut self) {
        while let Ok(sample) = self.consumer.pop() {
            self.sample_buffer[self.write_pos] = sample;
            self.write_pos = (self.write_pos + 1) % FFT_SIZE;
            self.filled = (self.filled + 1).min(FFT_SIZE);
        }

        if self.filled == FFT_SIZE {
            // Read in chronological order, starting from the oldest sample. The index is
            // advanced by hand so the `% FFT_SIZE` division is not paid per sample.
            let mut index = self.write_pos;
            for i in 0..FFT_SIZE {
                self.input[i] = self.sample_buffer[index] * self.window[i];
                index += 1;
                if index == FFT_SIZE {
                    index = 0;
                }
            }

            if self.fft.process(&mut self.input, &mut self.output).is_ok() {
                for (i, bin) in self.output.iter().take(BIN_COUNT).enumerate() {
                    let mag = (bin.re * bin.re + bin.im * bin.im).sqrt() / FFT_SIZE as f32;
                    self.db_bins[i] = (20.0 * mag.max(1e-4).log10()).clamp(-80.0, 12.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rtrb::RingBuffer;

    #[test]
    fn rolling_buffer_keeps_the_most_recent_samples_in_order() {
        let (mut producer, consumer) = RingBuffer::new(FFT_SIZE + 8);
        let mut analyzer = SpectrumAnalyzer::new(consumer);

        // Push more than one full window so the ring has wrapped at least once.
        let total = FFT_SIZE + 5;
        for i in 0..total {
            producer.push(i as f32).expect("ring buffer has room");
        }

        analyzer.process_fft();

        // Reading from `write_pos` must yield the last FFT_SIZE samples in chronological
        // order. (`realfft` reuses `input` as scratch, so inspect the ring directly.)
        let first = total - FFT_SIZE;
        for i in 0..FFT_SIZE {
            let index = (analyzer.write_pos + i) % FFT_SIZE;
            let expected = (first + i) as f32;
            assert_eq!(
                analyzer.sample_buffer[index], expected,
                "ring sample {i} out of order after wrap"
            );
        }
    }

    #[test]
    fn buffer_does_not_produce_a_spectrum_until_full() {
        let (mut producer, consumer) = RingBuffer::new(FFT_SIZE + 8);
        let mut analyzer = SpectrumAnalyzer::new(consumer);

        for i in 0..FFT_SIZE - 1 {
            producer.push(i as f32).expect("ring buffer has room");
        }

        analyzer.process_fft();

        assert!(analyzer.db_bins.iter().all(|&db| db == -80.0));
    }
}
