//! DSP correctness acceptance tests for Phase 0 (T1-T9).
//!
//! Measurement method (see `PHASE0_DEEPSEEK_PROMPT_v2.md` section 7): 0.1-peak sine
//! tones with an f64 phase accumulator, rendered as f32 through a fresh processor,
//! discarding 48000 frames and then measuring 48000 frames with f64 accumulators.
//! Levels are `10 log10(sum y^2 / sum x^2)`. Fast cases run with `cargo test`;
//! sweeps are `#[ignore]` and run explicitly in release mode.

use std::f64::consts::PI;

use spectral_orgasm::dsp::chain::{CombParams, ProcessingValues, SpectralProcessor};
use spectral_orgasm::dsp::transientshaper::TransientProcessor;

const SR: f32 = 48_000.0;

fn base_values() -> ProcessingValues {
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

fn sine(len: usize, freq: f64, peak: f64) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = 2.0 * PI * freq * i as f64 / f64::from(SR);
            (peak * phase.sin()) as f32
        })
        .collect()
}

fn render_mono(values: &ProcessingValues, input: &[f32]) -> Vec<f32> {
    let mut processor = SpectralProcessor::new(SR);
    processor.prepare_block(values);
    input
        .iter()
        .map(|&sample| processor.process_mono_sample(sample, values))
        .collect()
}

fn render_stereo(
    values: &ProcessingValues,
    left: &[f32],
    right: &[f32],
) -> Vec<(f32, f32)> {
    let mut processor = SpectralProcessor::new(SR);
    processor.prepare_block(values);
    left.iter()
        .zip(right)
        .map(|(&l, &r)| processor.process_stereo_sample(l, r, values))
        .collect()
}

fn level_db(values: &ProcessingValues, freq: f64) -> f64 {
    const DISCARD: usize = 48_000;
    const MEASURE: usize = 48_000;
    let input = sine(DISCARD + MEASURE, freq, 0.1);
    let output = render_mono(values, &input);
    let mut y2 = 0.0_f64;
    let mut x2 = 0.0_f64;
    for i in DISCARD..DISCARD + MEASURE {
        let y = output[i] as f64;
        let x = input[i] as f64;
        y2 += y * y;
        x2 += x * x;
    }
    10.0 * (y2 / x2).log10()
}

// ---------------------------------------------------------------------------
// T3 (D1): recovery after invalid / overflow samples
// ---------------------------------------------------------------------------

fn t3_configs() -> Vec<(&'static str, ProcessingValues)> {
    let mut out = Vec::new();

    out.push(("plain", base_values()));

    let mut dc = base_values();
    dc.dc_blocker = true;
    out.push(("dc", dc));

    let mut web = base_values();
    web.web_mode = true;
    out.push(("web", web));

    let mut routing = base_values();
    routing.dc_blocker = true;
    routing.solo = [false, true, false];
    routing.bypass = [true, false, false];
    out.push(("routing", routing));

    out.push(("dc+web+routing", {
        let mut v = base_values();
        v.dc_blocker = true;
        v.web_mode = true;
        v.solo = [false, true, false];
        v.bypass = [true, false, false];
        v
    }));

    out
}

#[test]
fn t3_invalid_samples_recover_after_dc_blocker() {
    let values = t3_configs().into_iter().find(|(n, _)| *n == "dc").unwrap().1;
    let len = 48_000;
    let mut signal = sine(len, 1_000.0, 0.1);
    let bad_index = 24_000;
    signal[bad_index] = f32::NAN;

    let mut control_input = signal.clone();
    control_input[bad_index] = 0.0;

    let actual = render_mono(&values, &signal);
    let control = render_mono(&values, &control_input);

    let mut peak_err = 0.0_f32;
    for i in (bad_index + 1)..len {
        peak_err = peak_err.max((actual[i] - control[i]).abs());
    }
    assert!(
        peak_err <= 1e-6,
        "DC-on NaN sample did not recover like a zero-substituted control: peak error {peak_err}"
    );

    let tail = &actual[len - 1_000..];
    let rms = (tail.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / 1_000.0).sqrt();
    assert!(rms > 0.01, "tail RMS {rms} shows the chain stayed silent");
}

#[test]
fn t3_detector_recovers_after_invalid_sample() {
    let sr = 48_000.0;
    let mut shaper = TransientProcessor::new(sr, 5.0, 50.0, 20.0, 200.0);

    // Corrupt the envelope with a non-finite sample, then probe with a 0.1 step at
    // +6 dB Attack. A poisoned follower stays silent (0.0); a recovered one produces
    // the documented single-sample attack response of about 0.174605.
    let _ = shaper.process(f32::NAN, 6.0, 0.0);
    let _ = shaper.process(0.0, 6.0, 0.0);
    let probe = shaper.process(0.1, 6.0, 0.0);

    assert!(
        (probe - 0.174_605).abs() < 2e-3,
        "transient probe after NaN was {probe}, expected about 0.174605"
    );
}

#[test]
fn t3_invalid_and_overflow_samples_match_zero_control() {
    let len = 96_000;
    let bad_positions = [0usize, 48_000];

    for (config_name, values) in t3_configs() {
        for &bad_index in &bad_positions {
            for &(bad, expect_replacement) in &[
                (f32::NAN, true),
                (f32::INFINITY, true),
                (f32::NEG_INFINITY, true),
                (f32::MAX, false),
                (f32::MIN, false),
                (1.0e30_f32, false),
                (-1.0e30_f32, false),
            ] {
                let mut signal = sine(len, 1_000.0, 0.1);
                signal[bad_index] = bad;

                let mut control_input = signal.clone();
                control_input[bad_index] = 0.0;

                let actual = render_mono(&values, &signal);
                let control = render_mono(&values, &control_input);

                let mut peak_err = 0.0_f32;
                for i in (bad_index + 1)..len {
                    peak_err = peak_err.max((actual[i] - control[i]).abs());
                }

                if expect_replacement {
                    assert!(
                        peak_err <= 1e-6,
                        "{config_name} bad={bad} at {bad_index}: peak error {peak_err} vs zero control"
                    );
                } else {
                    let start = len - 1_000;
                    let mut tail_err = 0.0_f32;
                    for i in start..len {
                        tail_err = tail_err.max((actual[i] - control[i]).abs());
                    }
                    assert!(
                        tail_err <= 1e-4,
                        "{config_name} bad={bad} at {bad_index}: tail error {tail_err} vs zero control"
                    );
                }

                let start = len - 1_000;
                let rms = (actual[start..]
                    .iter()
                    .map(|&v| f64::from(v) * f64::from(v))
                    .sum::<f64>()
                    / 1_000.0)
                    .sqrt();
                assert!(
                    rms > 0.01,
                    "{config_name} bad={bad} at {bad_index}: tail RMS {rms} stayed silent"
                );
            }
        }
    }
}

#[test]
fn t3_overflow_from_input_gain_matches_zero_control() {
    let len = 48_000;
    let bad_index = 12_000;
    for &(gain_db_linear, bad) in &[
        (2.0_f32, f32::MAX),
        (2.0_f32, f32::MIN),
        (2.0_f32, f32::NAN),
        (4.0_f32, f32::MAX),
    ] {
        let mut values = base_values();
        values.input_gain = gain_db_linear;
        values.dc_blocker = true;

        let mut signal = sine(len, 1_000.0, 0.1);
        signal[bad_index] = bad;
        let mut control_input = signal.clone();
        control_input[bad_index] = 0.0;

        let actual = render_mono(&values, &signal);
        let control = render_mono(&values, &control_input);

        let mut peak_err = 0.0_f32;
        for i in (bad_index + 1)..len {
            peak_err = peak_err.max((actual[i] - control[i]).abs());
        }
        assert!(
            peak_err <= 1e-6,
            "gain {gain_db_linear} bad={bad}: peak error {peak_err}"
        );
    }
}

#[test]
fn t3_bad_sample_does_not_touch_the_other_channel() {
    let len = 24_000;
    let bad_index = 6_000;

    let left = sine(len, 1_000.0, 0.1);
    let right = sine(len, 350.0, 0.08);
    let mut left_control = left.clone();
    left_control[bad_index] = 0.0;

    for (config_name, values) in t3_configs() {
        let mut bad_left = left.clone();
        bad_left[bad_index] = f32::NAN;
        let actual = render_stereo(&values, &bad_left, &right);
        let control = render_stereo(&values, &left_control, &right);
        for i in 0..len {
            assert_eq!(
                actual[i].1.to_bits(),
                control[i].1.to_bits(),
                "{config_name}: right channel changed at frame {i}"
            );
        }

        let mut bad_right = right.clone();
        bad_right[bad_index] = f32::INFINITY;
        let mut right_control = right.clone();
        right_control[bad_index] = 0.0;
        let actual = render_stereo(&values, &left, &bad_right);
        let control = render_stereo(&values, &left, &right_control);
        for i in 0..len {
            assert_eq!(
                actual[i].0.to_bits(),
                control[i].0.to_bits(),
                "{config_name}: left channel changed at frame {i}"
            );
        }
    }
}

#[allow(dead_code)]
fn _keep_helpers_used() {
    let _ = level_db;
    let _ = SR;
}
