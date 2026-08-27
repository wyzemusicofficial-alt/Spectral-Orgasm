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
    /// Rolling window of the most recent mono-mix samples.
    sample_buffer: Vec<f32>,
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
            sample_buffer: Vec::with_capacity(FFT_SIZE),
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
            self.sample_buffer.push(sample);
            if self.sample_buffer.len() > FFT_SIZE {
                self.sample_buffer.remove(0);
            }
        }

        if self.sample_buffer.len() == FFT_SIZE {
            for (i, s) in self.sample_buffer.iter().enumerate() {
                self.input[i] = *s * self.window[i];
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
