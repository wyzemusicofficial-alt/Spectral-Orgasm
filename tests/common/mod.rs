//! Shared helpers for the DSP correctness acceptance tests (T1-T9).
//!
//! Measurement method (see `PHASE0_DEEPSEEK_PROMPT_v2.md` section 7): 0.1-peak sine
//! tones with an f64 phase accumulator, rendered as f32 through a fresh processor,
//! discarding 48000 frames and then measuring 48000 frames with f64 accumulators.
//! Levels are `10 log10(sum y^2 / sum x^2)`. Fast cases run with `cargo test`;
//! sweeps are `#[ignore]` and run explicitly in release mode.

#![allow(dead_code)]

use std::f64::consts::PI;

use spectral_orgasm::dsp::chain::{CombParams, ProcessingValues, SpectralProcessor};

pub const SR: f32 = 48_000.0;

pub fn base_values() -> ProcessingValues {
    ProcessingValues {
        input_gain: 1.0,
        output_gain: 1.0,
        mix: 1.0,
        low_attack: 0.0,
        low_sustain: 0.0,
        mid_attack: 0.0,
        mid_sustain: 0.0,
        high_attack: 0.0,
        high_sustain: 0.0,
        low_gain: 1.0,
        mid_gain: 1.0,
        high_gain: 1.0,
        low_freq: 200.0,
        high_freq: 4000.0,
        env_attack_ms: 5.0,
        env_release_ms: 50.0,
        low_fast_attack_mult: 1.0,
        low_fast_release_mult: 1.0,
        low_slow_attack_mult: 4.0,
        low_slow_release_mult: 4.0,
        mid_fast_attack_mult: 1.0,
        mid_fast_release_mult: 1.0,
        mid_slow_attack_mult: 4.0,
        mid_slow_release_mult: 4.0,
        high_fast_attack_mult: 1.0,
        high_fast_release_mult: 1.0,
        high_slow_attack_mult: 4.0,
        high_slow_release_mult: 4.0,
        web_low: CombParams {
            delay_ms: 5.0,
            feedback: 0.5,
            mix: 0.5,
        },
        web_mid: CombParams {
            delay_ms: 3.0,
            feedback: 0.5,
            mix: 0.5,
        },
        web_high: CombParams {
            delay_ms: 1.5,
            feedback: 0.5,
            mix: 0.5,
        },
        web_mode: false,
        delta: false,
        safety_clip: false,
        dc_blocker: false,
        solo: [false; 3],
        bypass: [false; 3],
    }
}

pub fn sine(len: usize, freq: f64, peak: f64) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = 2.0 * PI * freq * i as f64 / f64::from(SR);
            (peak * phase.sin()) as f32
        })
        .collect()
}

pub fn render_mono(values: &ProcessingValues, input: &[f32]) -> Vec<f32> {
    let mut processor = SpectralProcessor::new(SR);
    processor.prepare_block(values);
    input
        .iter()
        .map(|&sample| processor.process_mono_sample(sample, values))
        .collect()
}

pub fn render_stereo(values: &ProcessingValues, left: &[f32], right: &[f32]) -> Vec<(f32, f32)> {
    let mut processor = SpectralProcessor::new(SR);
    processor.prepare_block(values);
    left.iter()
        .zip(right)
        .map(|(&l, &r)| processor.process_stereo_sample(l, r, values))
        .collect()
}

pub fn sine_at(len: usize, freq: f64, peak: f64, sample_rate: f64) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = 2.0 * PI * freq * i as f64 / sample_rate;
            (peak * phase.sin()) as f32
        })
        .collect()
}

pub fn render_mono_at(values: &ProcessingValues, input: &[f32], sample_rate: f32) -> Vec<f32> {
    let mut processor = SpectralProcessor::new(sample_rate);
    processor.prepare_block(values);
    input
        .iter()
        .map(|&sample| processor.process_mono_sample(sample, values))
        .collect()
}

pub fn max_abs(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()))
}

pub fn cosine_at(len: usize, freq: f64, peak: f64, sample_rate: f64) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = 2.0 * PI * freq * i as f64 / sample_rate;
            (peak * phase.cos()) as f32
        })
        .collect()
}
