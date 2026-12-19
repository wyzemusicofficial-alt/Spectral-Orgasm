//! DSP correctness acceptance tests for Phase 0 (T1-T9).
//!
//! Measurement method (see `PHASE0_DEEPSEEK_PROMPT_v2.md` section 7): 0.1-peak sine
//! tones with an f64 phase accumulator, rendered as f32 through a fresh processor,
//! discarding 48000 frames and then measuring 48000 frames with f64 accumulators.
//! Levels are `10 log10(sum y^2 / sum x^2)`. Fast cases run with `cargo test`;
//! sweeps are `#[ignore]` and run explicitly in release mode.

use std::f64::consts::PI;

use spectral_orgasm::dsp::biquad::BiquadCoeffs;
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

fn render_stereo(values: &ProcessingValues, left: &[f32], right: &[f32]) -> Vec<(f32, f32)> {
    let mut processor = SpectralProcessor::new(SR);
    processor.prepare_block(values);
    left.iter()
        .zip(right)
        .map(|(&l, &r)| processor.process_stereo_sample(l, r, values))
        .collect()
}

fn level_db(values: &ProcessingValues, freq: f64) -> f64 {
    level_db_at(values, freq, f64::from(SR))
}

fn sine_at(len: usize, freq: f64, peak: f64, sample_rate: f64) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = 2.0 * PI * freq * i as f64 / sample_rate;
            (peak * phase.sin()) as f32
        })
        .collect()
}

fn render_mono_at(values: &ProcessingValues, input: &[f32], sample_rate: f32) -> Vec<f32> {
    let mut processor = SpectralProcessor::new(sample_rate);
    processor.prepare_block(values);
    input
        .iter()
        .map(|&sample| processor.process_mono_sample(sample, values))
        .collect()
}

fn level_db_at(values: &ProcessingValues, freq: f64, sample_rate: f64) -> f64 {
    const DISCARD: usize = 48_000;
    const MEASURE: usize = 48_000;
    let input = sine_at(DISCARD + MEASURE, freq, 0.1, sample_rate);
    let output = render_mono_at(values, &input, sample_rate as f32);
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
    let values = t3_configs()
        .into_iter()
        .find(|(n, _)| *n == "dc")
        .unwrap()
        .1;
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
    let rms = (tail
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / 1_000.0)
        .sqrt();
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

// ---------------------------------------------------------------------------
// T5 (D2): Web mode stale-history and toggle transitions
// ---------------------------------------------------------------------------

fn web_values(delays: [f32; 3], feedback: f32, mix: f32) -> ProcessingValues {
    let mut values = base_values();
    values.web_mode = true;
    values.web_low = CombParams {
        delay_ms: delays[0],
        feedback,
        mix,
    };
    values.web_mid = CombParams {
        delay_ms: delays[1],
        feedback,
        mix,
    };
    values.web_high = CombParams {
        delay_ms: delays[2],
        feedback,
        mix,
    };
    values
}

fn history_peak(delays: [f32; 3], stereo: bool) -> f32 {
    let mut values = web_values(delays, 0.5, 0.5);
    let mut processor = SpectralProcessor::new(SR);
    processor.prepare_block(&values);

    // One 0.5 impulse with Web on, then long enough for echoes to live in the buffers.
    for i in 0..4_000usize {
        let x = if i == 0 { 0.5 } else { 0.0 };
        if stereo {
            let _ = processor.process_stereo_sample(x, x * 0.7, &values);
        } else {
            let _ = processor.process_mono_sample(x, &values);
        }
    }

    values.web_mode = false;
    let mut remaining = 96_000usize;
    while remaining > 0 {
        let block = remaining.min(512);
        processor.prepare_block(&values);
        for _ in 0..block {
            if stereo {
                let _ = processor.process_stereo_sample(0.0, 0.0, &values);
            } else {
                let _ = processor.process_mono_sample(0.0, &values);
            }
        }
        remaining -= block;
    }

    values.web_mode = true;
    let mut peak = 0.0_f32;
    remaining = 4_800;
    while remaining > 0 {
        let block = remaining.min(512);
        processor.prepare_block(&values);
        for _ in 0..block {
            if stereo {
                let (l, r) = processor.process_stereo_sample(0.0, 0.0, &values);
                peak = peak.max(l.abs()).max(r.abs());
            } else {
                let out = processor.process_mono_sample(0.0, &values);
                peak = peak.max(out.abs());
            }
        }
        remaining -= block;
    }
    peak
}

#[test]
fn t5_web_history_is_not_replayed_after_being_off() {
    let default = [50.0, 50.0, 50.0];
    let fractional = [5.37, 3.21, 1.73];

    for (name, delays, stereo) in [
        ("default", default, false),
        ("fractional", fractional, false),
        ("default stereo", default, true),
    ] {
        let peak = history_peak(delays, stereo);
        assert!(
            peak <= 1e-6,
            "{name}: stale Web echo peak {peak} after 2 s off"
        );
    }
}

#[test]
fn t5_web_repeated_toggles_and_reset_leave_clean_buffers() {
    let delays = [50.0, 50.0, 50.0];
    let mut values = web_values(delays, 0.5, 0.5);
    let mut processor = SpectralProcessor::new(SR);

    let run_zeros =
        |processor: &mut SpectralProcessor, values: &mut ProcessingValues, blocks: usize| {
            let mut peak = 0.0_f32;
            for _ in 0..blocks {
                processor.prepare_block(values);
                for _ in 0..512 {
                    peak = peak.max(processor.process_mono_sample(0.0, values).abs());
                }
            }
            peak
        };

    // First burst.
    processor.prepare_block(&values);
    for i in 0..4_000usize {
        let x = if i == 0 { 0.5 } else { 0.0 };
        let _ = processor.process_mono_sample(x, &values);
    }

    // Off long enough to clear, then on with a new burst, then off long again.
    values.web_mode = false;
    let _ = run_zeros(&mut processor, &mut values, 190);
    values.web_mode = true;
    processor.prepare_block(&values);
    for i in 0..300usize {
        let x = if i == 0 { 0.5 } else { 0.0 };
        let _ = processor.process_mono_sample(x, &values);
    }
    values.web_mode = false;
    let _ = run_zeros(&mut processor, &mut values, 190);
    values.web_mode = true;
    let peak = run_zeros(&mut processor, &mut values, 10);
    assert!(peak <= 1e-6, "repeated toggles left echo peak {peak}");

    // Reset while Web is on clears the delay lines.
    values.web_mode = true;
    processor.prepare_block(&values);
    for i in 0..4_000usize {
        let x = if i == 0 { 0.5 } else { 0.0 };
        let _ = processor.process_mono_sample(x, &values);
    }
    processor.reset();
    let peak = run_zeros(&mut processor, &mut values, 10);
    assert!(peak <= 1e-6, "reset left echo peak {peak}");
}

fn live_modes(warm_blocks: usize, toggle_blocks: usize) -> Vec<bool> {
    let mut modes = vec![true; warm_blocks];
    for i in 0..toggle_blocks {
        modes.push(i % 2 == 1);
    }
    modes
}

fn render_live(modes: &[bool], block: usize, input: &[f32]) -> Vec<f32> {
    let mut values = base_values();
    let mut processor = SpectralProcessor::new(SR);
    let mut out = Vec::with_capacity(modes.len() * block);
    for (bi, &mode) in modes.iter().enumerate() {
        values.web_mode = mode;
        processor.prepare_block(&values);
        let start = bi * block;
        let end = (start + block).min(input.len());
        for &sample in &input[start..end] {
            out.push(processor.process_mono_sample(sample, &values));
        }
    }
    out
}

fn check_live_edges(name: &str, block: usize, warm_blocks: usize, toggle_blocks: usize) {
    let modes = live_modes(warm_blocks, toggle_blocks);
    let total = modes.len() * block;
    let input = sine(total, 1_000.0, 0.125);
    let actual = render_live(&modes, block, &input);

    let mut worst_first = 0.0_f32;
    let mut worst_err_delta = 0.0_f32;

    for edge in warm_blocks..modes.len() {
        let mut branch_modes = modes[..=edge].to_vec();
        branch_modes[edge] = modes[edge - 1];
        let branch = render_live(&branch_modes, block, &input[..(edge + 1) * block]);

        let start = edge * block;
        let first = (actual[start] - branch[start]).abs();
        worst_first = worst_first.max(first);
        assert!(
            first <= 0.001,
            "{name} edge block {edge}: first-frame excess {first}"
        );

        let mut prev_err = actual[start] - branch[start];
        for i in 1..block {
            let err = actual[start + i] - branch[start + i];
            worst_err_delta = worst_err_delta.max((err - prev_err).abs());
            prev_err = err;
        }
    }
    eprintln!(
        "{name}: worst first-frame excess {worst_first:.6}, worst error delta {worst_err_delta:.6}"
    );
    assert!(
        worst_err_delta <= 0.02,
        "{name}: deferred jump in fade, worst adjacent error delta {worst_err_delta}"
    );
}

#[test]
fn t5_web_live_toggle_fades_instead_of_jumping() {
    check_live_edges("512-block", 512, 96, 64);
    check_live_edges("120-frame reversals", 120, 96, 64);
}

#[test]
fn t5_web_on_at_activation_and_reset_does_not_fade() {
    let values = web_values([5.0, 3.0, 1.5], 0.5, 0.5);
    let mut input = vec![0.0_f32; 4_800];
    input[0] = 0.5;

    let mut fresh = SpectralProcessor::new(SR);
    fresh.prepare_block(&values);
    let fresh_out: Vec<f32> = input
        .iter()
        .map(|&x| fresh.process_mono_sample(x, &values))
        .collect();

    // Fade-in would make the first 480 frames differ from settled Web processing.
    let mut settled = SpectralProcessor::new(SR);
    settled.prepare_block(&values);
    for _ in 0..480 {
        let _ = settled.process_mono_sample(0.0, &values);
    }
    let settled_out: Vec<f32> = input
        .iter()
        .map(|&x| settled.process_mono_sample(x, &values))
        .collect();
    for i in 0..200 {
        assert_eq!(
            fresh_out[i].to_bits(),
            settled_out[i].to_bits(),
            "activation faded Web at frame {i}"
        );
    }

    // Reset while Web is on must behave like a fresh activation.
    let mut processed = SpectralProcessor::new(SR);
    processed.prepare_block(&values);
    for &x in &input {
        let _ = processed.process_mono_sample(x, &values);
    }
    processed.reset();
    processed.prepare_block(&values);
    let reset_out: Vec<f32> = input
        .iter()
        .map(|&x| processed.process_mono_sample(x, &values))
        .collect();
    for i in 0..input.len() {
        assert_eq!(
            reset_out[i].to_bits(),
            fresh_out[i].to_bits(),
            "reset with Web on differed at frame {i}"
        );
    }
}

// ---------------------------------------------------------------------------
// T1 (D5): wet flatness through real renders (SOUND A)
// ---------------------------------------------------------------------------

fn split_values(low_freq: f32, high_freq: f32) -> ProcessingValues {
    let mut values = base_values();
    values.low_freq = low_freq;
    values.high_freq = high_freq;
    values
}

fn measure_flat(values: &ProcessingValues, tone: f64, sample_rate: f64, label: &str) -> f64 {
    let db = level_db_at(values, tone, sample_rate);
    eprintln!(
        "T1 {label} sr={sample_rate} low={} high={} tone={tone} -> {db:+.5} dB",
        values.low_freq, values.high_freq
    );
    db
}

#[test]
fn t1_wet_flatness_close_splits_and_corners() {
    // Baseline before D5: 500/1000 at 500/610/1000 Hz = -2.75491/-3.55960/-1.08260 dB.
    let cases: &[(f32, f32, &[f64])] = &[
        (500.0, 1000.0, &[500.0, 610.0, 1000.0]),
        (200.0, 4000.0, &[195.0, 200.0, 1000.0, 4000.0, 4182.0]),
        (20.0, 1000.0, &[20.0, 500.0, 1000.0]),
        (21.0, 1000.0, &[21.0, 500.0, 1000.0]),
        (22.0, 4000.0, &[22.0, 1000.0, 4000.0]),
        (41.0, 15960.0, &[41.0, 1000.0, 15960.0]),
        (20.0, 16000.0, &[20.0, 1000.0, 16000.0]),
        (200.0, 1000.0, &[200.0, 1000.0]),
        (500.0, 4000.0, &[500.0, 4000.0]),
        (200.0, 15960.0, &[200.0, 15960.0]),
        (500.0, 16000.0, &[500.0, 16000.0]),
    ];

    let mut failures = Vec::new();
    for &(low, high, tones) in cases {
        let values = split_values(low, high);
        for &tone in tones {
            let db = measure_flat(&values, tone, 48_000.0, "fast");
            if db.abs() > 0.10 {
                failures.push(format!("low={low} high={high} tone={tone}: {db:+.5} dB"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "flatness target exceeded (|error| <= 0.10 dB):\n{}",
        failures.join("\n")
    );
}

#[test]
fn t1_wet_flatness_other_sample_rates() {
    let mut failures = Vec::new();
    for &(sr, low, high, tones) in &[
        (
            44_100.0_f64,
            500.0_f32,
            1000.0_f32,
            &[500.0, 610.0, 1000.0][..],
        ),
        (44_100.0, 200.0, 4000.0, &[200.0, 4000.0]),
        (96_000.0, 500.0, 1000.0, &[500.0, 610.0, 1000.0]),
        (96_000.0, 200.0, 4000.0, &[200.0, 4000.0]),
    ] {
        let values = split_values(low, high);
        for &tone in tones {
            let db = measure_flat(&values, tone, sr, "rate");
            if db.abs() > 0.10 {
                failures.push(format!(
                    "sr={sr} low={low} high={high} tone={tone}: {db:+.5} dB"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "flatness target exceeded at other sample rates:\n{}",
        failures.join("\n")
    );
}

// ---------------------------------------------------------------------------
// T2 (D4): phase-matched Mix and Delta
// ---------------------------------------------------------------------------

const T2_TONES: [f64; 18] = [
    50.0, 100.0, 150.0, 175.0, 195.0, 200.0, 225.0, 250.0, 400.0, 1000.0, 2000.0, 3500.0, 4000.0,
    4182.0, 4250.0, 4500.0, 8000.0, 16000.0,
];

fn max_abs(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()))
}

fn residual_peak(values: &ProcessingValues, input: &[f32]) -> f32 {
    max_abs(&render_mono_at(values, input, SR))
}

#[test]
fn t2_neutral_mix_matches_wet_and_is_flat() {
    let wet_values = base_values();
    let mut mix50 = base_values();
    mix50.mix = 0.5;

    let mut failures = Vec::new();
    for &tone in &T2_TONES {
        let wet = level_db_at(&wet_values, tone, 48_000.0);
        let half = level_db_at(&mix50, tone, 48_000.0);
        eprintln!("T2 tone {tone}: wet {wet:+.5} dB, mix50 {half:+.5} dB");
        if (half - wet).abs() > 0.001 {
            failures.push(format!("tone {tone}: mix50 {half:+.5} vs wet {wet:+.5} dB"));
        }
        if half.abs() > 0.10 {
            failures.push(format!("tone {tone}: mix50 {half:+.5} dB is not flat"));
        }
    }
    assert!(
        failures.is_empty(),
        "Mix 50% is not phase-matched to the neutral wet path:\n{}",
        failures.join("\n")
    );

    // Mix 0% is the crossover all-pass of the input: flat magnitude, shifted phase
    // (not a bit-exact bypass). Mix 100% is the wet path.
    let mut mix0 = base_values();
    mix0.mix = 0.0;
    let mut mix100 = base_values();
    mix100.mix = 1.0;
    for &tone in &[50.0, 195.0, 200.0, 1000.0, 4000.0, 4182.0, 16000.0] {
        let db0 = level_db_at(&mix0, tone, 48_000.0);
        let db100 = level_db_at(&mix100, tone, 48_000.0);
        assert!(
            db0.abs() <= 0.10,
            "Mix 0% tone {tone}: {db0:+.5} dB not flat"
        );
        assert!(
            db100.abs() <= 0.10,
            "Mix 100% tone {tone}: {db100:+.5} dB not flat"
        );
    }
    let input = sine(4_096, 200.0, 0.1);
    let out = render_mono_at(&mix0, &input, SR);
    let shifted = input
        .iter()
        .zip(&out)
        .map(|(&x, &y)| (x - y).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        shifted > 1e-3,
        "Mix 0% looked like a bit-exact bypass instead of the crossover all-pass (max diff {shifted})"
    );
}

#[test]
fn t2_neutral_delta_is_silent_but_shaping_leaves_residual() {
    let mut delta = base_values();
    delta.delta = true;

    // Tones across the range.
    for &tone in &T2_TONES {
        let input = sine_at(96_000, tone, 0.1, 48_000.0);
        let peak = residual_peak(&delta, &input);
        assert!(
            peak <= 1e-6,
            "neutral Delta residual {peak} at tone {tone} Hz"
        );
    }

    // Low-level impulses.
    let mut impulses = vec![0.0_f32; 24_000];
    for i in (0..impulses.len()).step_by(997) {
        impulses[i] = if i % 2 == 0 { 1e-3 } else { -5e-4 };
    }
    let peak = residual_peak(&delta, &impulses);
    assert!(peak <= 1e-6, "neutral Delta residual {peak} on impulses");

    // Deterministic noise (LCG).
    let mut seed = 0x1234_5678_u32;
    let noise: Vec<f32> = (0..24_000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / 16_777_215.0 - 0.5) * 0.2
        })
        .collect();
    let peak = residual_peak(&delta, &noise);
    assert!(peak <= 1e-6, "neutral Delta residual {peak} on noise");

    // A non-neutral control must leave a real residual.
    let mut boosted = delta;
    boosted.low_attack = 6.0;
    boosted.mid_attack = 6.0;
    boosted.high_attack = 6.0;
    let boosted_peak = residual_peak(&boosted, &impulses);
    assert!(
        boosted_peak > 1e-4,
        "Delta with +6 dB Attack boost stayed silent ({boosted_peak})"
    );
    eprintln!("T2 neutral delta <= 1e-6; +6 dB attack residual peak {boosted_peak}");
}

// ---------------------------------------------------------------------------
// T9 (D6): mute at the bottom of In/Out gain + anti-click ramp
// ---------------------------------------------------------------------------

fn cosine_at(len: usize, freq: f64, peak: f64, sample_rate: f64) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = 2.0 * PI * freq * i as f64 / sample_rate;
            (peak * phase.cos()) as f32
        })
        .collect()
}

#[test]
fn t9_minimum_gain_renders_exact_silence() {
    const SETTLE: usize = 720; // 15 ms at 48 kHz
    const MEASURE: usize = 48_000; // 1 s
    let configs: Vec<(&str, ProcessingValues)> = vec![
        ("mix100", base_values()),
        ("mix0", {
            let mut v = base_values();
            v.mix = 0.0;
            v
        }),
        ("delta", {
            let mut v = base_values();
            v.delta = true;
            v
        }),
        ("web", {
            let mut v = base_values();
            v.web_mode = true;
            v
        }),
        ("dc", {
            let mut v = base_values();
            v.dc_blocker = true;
            v
        }),
        ("web+dc+mix0", {
            let mut v = base_values();
            v.web_mode = true;
            v.dc_blocker = true;
            v.mix = 0.0;
            v
        }),
    ];

    let input = sine_at(SETTLE + MEASURE, 1_000.0, 0.1, 48_000.0);
    let right = sine_at(SETTLE + MEASURE, 350.0, 0.08, 48_000.0);

    for (name, cfg) in &configs {
        for side in ["in", "out"] {
            let mut values = *cfg;
            if side == "in" {
                values.input_gain = 0.0;
            } else {
                values.output_gain = 0.0;
            }

            let mono = render_mono_at(&values, &input, SR);
            for (i, &y) in mono.iter().enumerate().skip(SETTLE) {
                assert_eq!(
                    y, 0.0,
                    "{name}/{side} mono was not exact silence at frame {i}: {y}"
                );
            }

            let stereo = render_stereo(&values, &input, &right);
            for (i, &(l, r)) in stereo.iter().enumerate().skip(SETTLE) {
                assert_eq!(
                    l, 0.0,
                    "{name}/{side} stereo left was not exact silence at frame {i}: {l}"
                );
                assert_eq!(
                    r, 0.0,
                    "{name}/{side} stereo right was not exact silence at frame {i}: {r}"
                );
            }
        }
    }
}

fn ramp_render(use_input_gain: bool) -> (Vec<f32>, usize, usize, usize) {
    const BLOCK: usize = 512;
    const WARM: usize = 96;
    const HOLD: usize = 64;
    const AFTER: usize = 24;
    let blocks = WARM + HOLD + AFTER;
    let total = blocks * BLOCK;
    let input = cosine_at(total, 200.0, 0.125, 48_000.0);
    let mut values = base_values();
    let mut processor = SpectralProcessor::new(SR);
    let mut out = Vec::with_capacity(total);
    for block in 0..blocks {
        let gain = if !(WARM..WARM + HOLD).contains(&block) {
            1.0
        } else {
            0.0
        };
        if use_input_gain {
            values.input_gain = gain;
        } else {
            values.output_gain = gain;
        }
        processor.prepare_block(&values);
        for _ in 0..BLOCK {
            let i = out.len();
            out.push(processor.process_mono_sample(input[i], &values));
        }
    }
    (out, WARM * BLOCK, (WARM + HOLD) * BLOCK, total)
}

#[test]
fn t9_gain_changes_ramp_without_clicks() {
    for use_input_gain in [true, false] {
        let (out, mute_start, unmute_start, total) = ramp_render(use_input_gain);
        let label = if use_input_gain { "input" } else { "output" };

        let measure_start = mute_start.saturating_sub(1);
        let mut worst_jump = 0.0_f32;
        let mut worst_idx = 0usize;
        for i in measure_start..total {
            let jump = (out[i] - out[i - 1]).abs();
            if jump > worst_jump {
                worst_jump = jump;
                worst_idx = i;
            }
        }
        eprintln!(
            "{label}: worst jump {worst_jump:.6} at {worst_idx} (mute {mute_start}, unmute {unmute_start})"
        );
        assert!(
            worst_jump <= 0.005,
            "{label} gain ramp click: max adjacent jump {worst_jump} (ceiling 0.005)"
        );

        // 10 ms = 480 samples at 48 kHz. After the down-ramp the filtered tail decays;
        // once settled the output is exact silence for the rest of the hold.
        let ramp_len = 480usize;
        let last_nonzero = ((mute_start + ramp_len)..unmute_start)
            .rev()
            .find(|&i| out[i] != 0.0);
        eprintln!(
            "{label}: last nonzero before unmute at {:?} (ramp ends {})",
            last_nonzero,
            mute_start + ramp_len
        );
        let settled = mute_start + ramp_len + 4_800;
        for (i, &y) in out.iter().enumerate().take(unmute_start).skip(settled) {
            assert_eq!(
                y, 0.0,
                "{label} gain at minimum was not exact zero during hold at frame {i}"
            );
        }

        // After the up-ramp the signal is loud and finite again.
        let tail_start = unmute_start + ramp_len + 4_800;
        let tail_peak = max_abs(&out[tail_start..]);
        assert!(
            tail_peak > 0.11 && tail_peak.is_finite(),
            "{label} gain did not recover after ramp (tail peak {tail_peak})"
        );
        eprintln!(
            "T9 {label} ramp: worst adjacent jump {worst_jump:.6}, recovered tail peak {tail_peak:.6}"
        );
    }
}

#[test]
fn t9_nan_while_muted_is_silent_and_audio_resumes() {
    let mut muted = base_values();
    muted.input_gain = 0.0;
    let active = base_values();

    let mute_len = 4_096;
    let mut muted_input = sine_at(mute_len, 1_000.0, 0.1, 48_000.0);
    muted_input[1_234] = f32::NAN;

    let mut actual = SpectralProcessor::new(SR);
    actual.prepare_block(&muted);
    for &x in &muted_input {
        let y = actual.process_mono_sample(x, &muted);
        assert_eq!(y, 0.0, "muted chain leaked {y}");
        assert!(y.is_finite());
    }

    let mut control = SpectralProcessor::new(SR);
    control.prepare_block(&muted);
    for (i, &x) in muted_input.iter().enumerate() {
        let x = if i == 1_234 { 0.0 } else { x };
        let _ = control.process_mono_sample(x, &muted);
    }

    let after_len = 9_600;
    let after_input = sine_at(after_len, 1_000.0, 0.1, 48_000.0);
    actual.prepare_block(&active);
    control.prepare_block(&active);
    let mut actual_after = Vec::with_capacity(after_len);
    let mut control_after = Vec::with_capacity(after_len);
    for &x in &after_input {
        actual_after.push(actual.process_mono_sample(x, &active));
        control_after.push(control.process_mono_sample(x, &active));
    }
    for i in 0..after_len {
        assert!(
            actual_after[i].is_finite(),
            "non-finite after unmute at {i}"
        );
        assert_eq!(
            actual_after[i], control_after[i],
            "unmuted audio differed from zero-control at frame {i}"
        );
    }
    let peak = max_abs(&actual_after[1_000..]);
    assert!(
        peak > 0.05,
        "audio did not resume after unmuting (peak {peak})"
    );
    eprintln!("T9 NaN-while-muted: unmuted tail peak {peak:.6}");
}

fn gain_identity_render(input_gain: f32, output_gain: f32) -> Vec<f32> {
    let mut values = base_values();
    values.input_gain = input_gain;
    values.output_gain = output_gain;
    let mut processor = SpectralProcessor::new(SR);
    processor.prepare_block(&values);
    let mut seed = 0x1234_5678_u32;
    let mut out = Vec::with_capacity(2048);
    for i in 0..2048usize {
        let t = i as f64 / 48_000.0;
        let sine = (0.1 * (2.0 * PI * 1_000.0 * t).sin()) as f32;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((seed >> 8) as f32 / 16_777_215.0 - 0.5) * 0.2;
        out.push(processor.process_mono_sample(sine + noise, &values));
    }
    out
}

fn fnv1a_f32(output: &[f32]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &value in output {
        for byte in value.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

#[test]
fn t9_constant_non_minimum_gains_keep_pre_d6_output_bits() {
    // Captured from bb0528d (pre-D6) with the same render; every constant non-minimum
    // gain must keep the exact pre-change output bits. Includes the linear neighbours
    // of the -24 dB range minimum.
    let above_min = f32::from_bits((-24.0_f32).to_bits() - 1); // -23.999998
    let below_min = f32::from_bits((-24.0_f32).to_bits() + 1); // -24.000002
    let cases = [
        (
            above_min,
            0x56e6_1598_5ffb_f174_u64,
            0xa5a9_d48a_e3fe_059d_u64,
        ),
        (below_min, 0xbdcb_fdf0_3452_bbb9, 0xb1dd_491c_ad2b_616c),
        (-23.99, 0xe125_f9cf_b37e_a174, 0xb43d_e29f_2fe2_b2f1),
        (-12.0, 0x137e_bd41_5b90_2052, 0xd101_ca4e_7329_15f2),
        (0.0, 0xe959_319c_6a07_53a4, 0xe959_319c_6a07_53a4),
        (24.0, 0xf0bc_1d1c_ce09_c5b1, 0x0ec5_eb9a_7b41_2cbd),
    ];
    for (db, expected_input, expected_output) in cases {
        let linear = 10.0_f32.powf(db / 20.0);
        assert!(linear > 0.0, "test value {db} dB unexpectedly mute");
        let input_hash = fnv1a_f32(&gain_identity_render(linear, 1.0));
        let output_hash = fnv1a_f32(&gain_identity_render(1.0, linear));
        assert_eq!(
            input_hash, expected_input,
            "input gain {db} dB changed bits from pre-D6"
        );
        assert_eq!(
            output_hash, expected_output,
            "output gain {db} dB changed bits from pre-D6"
        );
    }
}

// ---------------------------------------------------------------------------
// T3 (D1): extra input-gain x2 and mid-ramp recovery coverage
// ---------------------------------------------------------------------------

#[test]
fn t3_input_gain_two_recovers_across_modes() {
    let len = 72_000;
    let bad_index = 24_000;
    for (config_name, mut values) in t3_configs() {
        values.input_gain = 2.0;
        for &bad in &[
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1.0e30_f32,
            -1.0e30_f32,
            f32::MAX,
            f32::MIN,
        ] {
            let mut signal = sine(len, 1_000.0, 0.1);
            signal[bad_index] = bad;
            let mut control_input = signal.clone();
            control_input[bad_index] = 0.0;

            let actual = render_mono(&values, &signal);
            let control = render_mono(&values, &control_input);

            let expect_replacement = !(bad * values.input_gain).is_finite();
            let mut peak_err = 0.0_f32;
            for i in (bad_index + 1)..len {
                peak_err = peak_err.max((actual[i] - control[i]).abs());
            }
            if expect_replacement {
                assert!(
                    peak_err <= 1e-6,
                    "{config_name} gain x2 bad={bad}: peak error {peak_err} vs zero control"
                );
            } else {
                let mut tail_err = 0.0_f32;
                for i in (len - 1_000)..len {
                    tail_err = tail_err.max((actual[i] - control[i]).abs());
                }
                assert!(
                    tail_err <= 1e-4,
                    "{config_name} gain x2 bad={bad}: tail error {tail_err} vs zero control"
                );
            }
            let tail = &actual[len - 1_000..];
            let rms = (tail
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / 1_000.0)
                .sqrt();
            assert!(
                rms > 0.01,
                "{config_name} gain x2 bad={bad}: tail RMS {rms} stayed silent"
            );
        }
    }
}

#[test]
fn t3_bad_sample_during_routing_ramp_recovers() {
    const EVENT: usize = 24_000;
    const BAD: usize = EVENT + 100; // inside the 15 ms (720 frame) routing ramp
    const TOTAL: usize = EVENT + 48_000;

    let left = sine(TOTAL, 1_000.0, 0.1);
    let right = sine(TOTAL, 350.0, 0.08);

    let render = |inject_bad: bool| -> Vec<(f32, f32)> {
        let mut values = base_values();
        values.dc_blocker = true;
        values.input_gain = 1.0;
        let mut processor = SpectralProcessor::new(SR);
        let mut out = Vec::with_capacity(TOTAL);
        for block in 0..TOTAL.div_ceil(512) {
            let start = block * 512;
            let end = (start + 512).min(TOTAL);
            if start >= EVENT {
                values.solo = [false, true, false];
                values.bypass = [false, true, false];
            }
            processor.prepare_block(&values);
            for i in start..end {
                let mut l = left[i];
                let r = right[i];
                if i == BAD {
                    l = if inject_bad { f32::NAN } else { 0.0 };
                }
                out.push(processor.process_stereo_sample(l, r, &values));
            }
        }
        out
    };

    let actual = render(true);
    let control = render(false);
    let mut peak_err = 0.0_f32;
    for i in (BAD + 1)..TOTAL {
        assert_eq!(
            actual[i].1.to_bits(),
            control[i].1.to_bits(),
            "right channel changed during routing ramp at frame {i}"
        );
        peak_err = peak_err.max((actual[i].0 - control[i].0).abs());
    }
    assert!(
        peak_err <= 1e-6,
        "bad sample during routing ramp: peak error {peak_err} vs zero control"
    );
    let tail = &actual[TOTAL - 1_000..];
    let rms = (tail
        .iter()
        .map(|&(l, _)| f64::from(l) * f64::from(l))
        .sum::<f64>()
        / 1_000.0)
        .sqrt();
    assert!(rms > 0.01, "routing ramp tail RMS {rms} stayed silent");
}

// ---------------------------------------------------------------------------
// T4: block invariance
// ---------------------------------------------------------------------------

fn deterministic_audio(seed: u32, len: usize) -> Vec<f32> {
    let mut state = seed;
    (0..len)
        .map(|i| {
            let t = i as f64 / f64::from(SR);
            let tone = 0.08 * (2.0 * PI * 220.0 * t).sin() + 0.04 * (2.0 * PI * 3_700.0 * t).sin();
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = ((state >> 8) as f64 / 16_777_215.0 - 0.5) * 0.03;
            (tone + noise) as f32
        })
        .collect()
}

fn render_static_mono(values: &ProcessingValues, input: &[f32], block: usize) -> Vec<f32> {
    let mut processor = SpectralProcessor::new(SR);
    let mut out = Vec::with_capacity(input.len());
    for chunk in input.chunks(block) {
        processor.prepare_block(values);
        for &x in chunk {
            out.push(processor.process_mono_sample(x, values));
        }
    }
    out
}

fn render_static_stereo(
    values: &ProcessingValues,
    left: &[f32],
    right: &[f32],
    block: usize,
) -> Vec<(f32, f32)> {
    let mut processor = SpectralProcessor::new(SR);
    let mut out = Vec::with_capacity(left.len());
    for start in (0..left.len()).step_by(block) {
        let end = (start + block).min(left.len());
        processor.prepare_block(values);
        for i in start..end {
            out.push(processor.process_stereo_sample(left[i], right[i], values));
        }
    }
    out
}

const T4_BLOCKS: [usize; 6] = [1, 32, 64, 127, 512, 1024];

#[test]
fn t4_static_settings_are_block_invariant() {
    let len = 5_000;
    let left = deterministic_audio(0x1357_9bdf, len);
    let right = deterministic_audio(0x2468_ace0, len);

    let mut configs = Vec::new();
    configs.push(("neutral", base_values()));
    configs.push(("web", {
        let mut v = base_values();
        v.web_mode = true;
        v
    }));
    configs.push(("shaped_mix_dc", {
        let mut v = base_values();
        v.low_attack = 6.0;
        v.mid_sustain = -4.0;
        v.high_attack = 3.0;
        v.mix = 0.37;
        v.dc_blocker = true;
        v
    }));
    configs.push(("routing_web_delta", {
        let mut v = base_values();
        v.web_mode = true;
        v.dc_blocker = true;
        v.delta = true;
        v.solo = [false, true, false];
        v.bypass = [true, false, false];
        v
    }));

    for (name, values) in &configs {
        let reference_mono = render_static_mono(values, &left, 64);
        let reference_stereo = render_static_stereo(values, &left, &right, 64);
        for &block in &T4_BLOCKS {
            let mono = render_static_mono(values, &left, block);
            assert_eq!(mono.len(), reference_mono.len(), "T4 mono length");
            for i in 0..len {
                assert_eq!(
                    mono[i].to_bits(),
                    reference_mono[i].to_bits(),
                    "T4 static mono {name} block {block} differed at frame {i}"
                );
            }
            let stereo = render_static_stereo(values, &left, &right, block);
            for i in 0..len {
                assert_eq!(
                    stereo[i].0.to_bits(),
                    reference_stereo[i].0.to_bits(),
                    "T4 static stereo {name} block {block} L differed at frame {i}"
                );
                assert_eq!(
                    stereo[i].1.to_bits(),
                    reference_stereo[i].1.to_bits(),
                    "T4 static stereo {name} block {block} R differed at frame {i}"
                );
            }
        }
    }
}

fn t4_events() -> Vec<(usize, ProcessingValues)> {
    let mut events = Vec::new();

    let mut v = base_values();
    v.mix = 0.5;
    v.web_mode = true;
    events.push((1_000, v));

    v.low_freq = 500.0;
    v.high_freq = 1_200.0;
    v.low_attack = 6.0;
    v.high_sustain = -3.0;
    events.push((2_000, v));

    v.input_gain = 0.5;
    v.output_gain = 0.5;
    v.solo = [true, false, false];
    v.bypass = [false, true, false];
    events.push((3_000, v));

    v.web_mode = false;
    v.delta = true;
    v.mix = 0.0;
    v.safety_clip = true;
    v.dc_blocker = true;
    events.push((4_000, v));

    v.web_mode = true;
    v.delta = false;
    v.mix = 0.8;
    v.safety_clip = false;
    v.input_gain = 2.0;
    v.output_gain = 1.25;
    v.solo = [false; 3];
    v.bypass = [false; 3];
    events.push((5_000, v));

    events
}

#[test]
fn t4_aligned_parameter_events_are_block_invariant() {
    let len = 6_000;
    let left = deterministic_audio(0x0bad_f00d, len);
    let right = deterministic_audio(0xfeed_beef, len);
    let events = t4_events();

    let render_mono = |block: usize| -> Vec<f32> {
        let mut processor = SpectralProcessor::new(SR);
        let mut values = base_values();
        let mut next_event = 0usize;
        let mut pos = 0usize;
        let mut out = vec![0.0_f32; len];
        while pos < len {
            while next_event < events.len() && events[next_event].0 == pos {
                values = events[next_event].1;
                next_event += 1;
            }
            let mut end = ((pos / block) + 1) * block;
            if next_event < events.len() {
                end = end.min(events[next_event].0);
            }
            end = end.min(len);
            processor.prepare_block(&values);
            for i in pos..end {
                out[i] = processor.process_mono_sample(left[i], &values);
            }
            pos = end;
        }
        out
    };

    let render_stereo = |block: usize| -> Vec<(f32, f32)> {
        let mut processor = SpectralProcessor::new(SR);
        let mut values = base_values();
        let mut next_event = 0usize;
        let mut pos = 0usize;
        let mut out = vec![(0.0_f32, 0.0_f32); len];
        while pos < len {
            while next_event < events.len() && events[next_event].0 == pos {
                values = events[next_event].1;
                next_event += 1;
            }
            let mut end = ((pos / block) + 1) * block;
            if next_event < events.len() {
                end = end.min(events[next_event].0);
            }
            end = end.min(len);
            processor.prepare_block(&values);
            for i in pos..end {
                out[i] = processor.process_stereo_sample(left[i], right[i], &values);
            }
            pos = end;
        }
        out
    };

    let reference_mono = render_mono(64);
    let reference_stereo = render_stereo(64);
    for &block in &T4_BLOCKS {
        let mono = render_mono(block);
        for i in 0..len {
            assert_eq!(
                mono[i].to_bits(),
                reference_mono[i].to_bits(),
                "T4 events mono block {block} differed at frame {i}"
            );
        }
        let stereo = render_stereo(block);
        for i in 0..len {
            assert_eq!(
                stereo[i].0.to_bits(),
                reference_stereo[i].0.to_bits(),
                "T4 events stereo block {block} L differed at frame {i}"
            );
            assert_eq!(
                stereo[i].1.to_bits(),
                reference_stereo[i].1.to_bits(),
                "T4 events stereo block {block} R differed at frame {i}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// T7: automation characterization (no general smoothing)
// ---------------------------------------------------------------------------

const T7_BLOCK: usize = 512;
const T7_WARM_BLOCKS: usize = 96;
const T7_CHANGE_BLOCKS: usize = 64;
const T7_TOTAL_FRAMES: usize = (T7_WARM_BLOCKS + T7_CHANGE_BLOCKS) * T7_BLOCK;

fn t7_boundary_jump(out: &[f32]) -> f32 {
    let mut worst = 0.0_f32;
    for block in T7_WARM_BLOCKS..(T7_WARM_BLOCKS + T7_CHANGE_BLOCKS) {
        let idx = block * T7_BLOCK;
        worst = worst.max((out[idx] - out[idx - 1]).abs());
    }
    worst
}

fn t7_max_adjacent_after_warmup(out: &[f32]) -> (f32, usize) {
    let start = T7_WARM_BLOCKS * T7_BLOCK;
    let mut worst = 0.0_f32;
    let mut worst_idx = start;
    for i in (start + 1)..out.len() {
        let delta = (out[i] - out[i - 1]).abs();
        if delta > worst {
            worst = delta;
            worst_idx = i;
        }
    }
    (worst, worst_idx)
}

fn t7_render_gain() -> Vec<f32> {
    let input = vec![0.125_f32; T7_TOTAL_FRAMES];
    let mut values = base_values();
    values.dc_blocker = false;
    values.output_gain = 1.0;
    let mut processor = SpectralProcessor::new(SR);
    let mut out = Vec::with_capacity(T7_TOTAL_FRAMES);
    for block in 0..(T7_WARM_BLOCKS + T7_CHANGE_BLOCKS) {
        if block >= T7_WARM_BLOCKS {
            let change = block - T7_WARM_BLOCKS;
            values.output_gain = if change.is_multiple_of(2) { 2.0 } else { 1.0 };
        }
        processor.prepare_block(&values);
        let start = block * T7_BLOCK;
        for &x in &input[start..start + T7_BLOCK] {
            out.push(processor.process_mono_sample(x, &values));
        }
    }
    out
}

fn t7_render_mix() -> Vec<f32> {
    let input = cosine_at(T7_TOTAL_FRAMES, 200.0, 0.125, f64::from(SR));
    let mut values = base_values();
    values.mix = 1.0;
    let mut processor = SpectralProcessor::new(SR);
    let mut out = Vec::with_capacity(T7_TOTAL_FRAMES);
    for block in 0..(T7_WARM_BLOCKS + T7_CHANGE_BLOCKS) {
        if block >= T7_WARM_BLOCKS {
            let change = block - T7_WARM_BLOCKS;
            values.mix = if change.is_multiple_of(2) { 0.0 } else { 1.0 };
        }
        processor.prepare_block(&values);
        let start = block * T7_BLOCK;
        for &x in &input[start..start + T7_BLOCK] {
            out.push(processor.process_mono_sample(x, &values));
        }
    }
    out
}

fn t7_render_split() -> Vec<f32> {
    let input = cosine_at(T7_TOTAL_FRAMES, 200.0, 0.125, f64::from(SR));
    let mut values = base_values();
    values.low_freq = 200.0;
    let mut processor = SpectralProcessor::new(SR);
    let mut out = Vec::with_capacity(T7_TOTAL_FRAMES);
    for block in 0..(T7_WARM_BLOCKS + T7_CHANGE_BLOCKS) {
        if block >= T7_WARM_BLOCKS {
            let change = block - T7_WARM_BLOCKS;
            values.low_freq = if change.is_multiple_of(2) {
                500.0
            } else {
                200.0
            };
        }
        processor.prepare_block(&values);
        let start = block * T7_BLOCK;
        for &x in &input[start..start + T7_BLOCK] {
            out.push(processor.process_mono_sample(x, &values));
        }
    }
    out
}

#[test]
fn t7_automation_characterization() {
    // Legacy measurements before D4/D5/D6: 0.12500516 (gain), 0.24935642 (Mix),
    // 0.00480192 (low split). Ceilings catch regressions only.
    let gain = t7_render_gain();
    let gain_jump = t7_boundary_jump(&gain);
    let (gain_adj, gain_adj_idx) = t7_max_adjacent_after_warmup(&gain);
    eprintln!(
        "T7 output gain 1<->2: boundary jump {gain_jump:.8}, post-warmup adjacent {gain_adj:.8} at frame {gain_adj_idx}"
    );
    assert!(
        gain_jump <= 0.126,
        "T7 output gain boundary jump {gain_jump} exceeds legacy ceiling 0.126"
    );
    assert!(
        gain_adj <= 0.126,
        "T7 output gain adjacent jump {gain_adj} exceeds ceiling 0.126"
    );

    let mix = t7_render_mix();
    let mix_jump = t7_boundary_jump(&mix);
    let (mix_adj, mix_adj_idx) = t7_max_adjacent_after_warmup(&mix);
    eprintln!(
        "T7 neutral Mix 1<->0: boundary jump {mix_jump:.8}, post-warmup adjacent {mix_adj:.8} at frame {mix_adj_idx}"
    );
    assert!(
        mix_jump <= 0.004,
        "T7 neutral Mix boundary jump {mix_jump} exceeds corrected ceiling 0.004"
    );
    assert!(
        mix_adj <= 0.004,
        "T7 neutral Mix adjacent jump {mix_adj} exceeds corrected ceiling 0.004"
    );

    let split = t7_render_split();
    let split_jump = t7_boundary_jump(&split);
    let (split_adj, split_adj_idx) = t7_max_adjacent_after_warmup(&split);
    eprintln!(
        "T7 low split 200<->500: boundary jump {split_jump:.8}, post-warmup adjacent {split_adj:.8} at frame {split_adj_idx}"
    );
    assert!(
        split_jump <= 0.006,
        "T7 low split boundary jump {split_jump} exceeds legacy ceiling 0.006"
    );
    // The compensated low band carries a 4000 Hz all-pass; an abrupt split change rings
    // through it between block boundaries. Keep the legacy ceiling check on the boundary
    // jump and bound the whole post-warm-up render generously to catch real regressions.
    assert!(
        split_adj <= 0.02,
        "T7 low split adjacent jump {split_adj} exceeds ring-down bound 0.02"
    );
}

#[test]
fn t7_stepped_controls_stay_finite_and_bounded() {
    let input = cosine_at(T7_TOTAL_FRAMES, 200.0, 0.05, f64::from(SR));
    let control_names = [
        "input_gain",
        "output_gain",
        "mix",
        "low_freq",
        "high_freq",
        "low_attack",
        "low_sustain",
        "mid_gain",
        "high_gain",
        "env_attack_release",
        "web_low_delay",
        "web_low_feedback",
        "web_low_mix",
        "web_mode",
        "delta",
        "safety_clip",
        "dc_blocker",
        "solo",
        "bypass",
    ];
    for name in control_names {
        let mut values = base_values();
        let mut processor = SpectralProcessor::new(SR);
        let mut peak = 0.0_f32;
        for block in 0..(T7_WARM_BLOCKS + T7_CHANGE_BLOCKS) {
            if block >= T7_WARM_BLOCKS {
                let high = (block - T7_WARM_BLOCKS).is_multiple_of(2);
                match name {
                    "input_gain" => values.input_gain = if high { 2.0 } else { 0.5 },
                    "output_gain" => values.output_gain = if high { 2.0 } else { 0.5 },
                    "mix" => values.mix = if high { 1.0 } else { 0.0 },
                    "low_freq" => values.low_freq = if high { 500.0 } else { 20.0 },
                    "high_freq" => values.high_freq = if high { 16000.0 } else { 1000.0 },
                    "low_attack" => values.low_attack = if high { 12.0 } else { -12.0 },
                    "low_sustain" => values.low_sustain = if high { 12.0 } else { -12.0 },
                    "mid_gain" => values.mid_gain = if high { 2.0 } else { 0.5 },
                    "high_gain" => values.high_gain = if high { 2.0 } else { 0.5 },
                    "env_attack_release" => {
                        if high {
                            values.env_attack_ms = 0.1;
                            values.env_release_ms = 10.0;
                        } else {
                            values.env_attack_ms = 100.0;
                            values.env_release_ms = 500.0;
                        }
                    }
                    "web_low_delay" => values.web_low.delay_ms = if high { 50.0 } else { 0.1 },
                    "web_low_feedback" => values.web_low.feedback = if high { 0.95 } else { -0.95 },
                    "web_low_mix" => values.web_low.mix = if high { 1.0 } else { 0.0 },
                    "web_mode" => values.web_mode = high,
                    "delta" => values.delta = high,
                    "safety_clip" => values.safety_clip = high,
                    "dc_blocker" => values.dc_blocker = high,
                    "solo" => values.solo = [high, false, !high],
                    "bypass" => values.bypass = [false, high, false],
                    other => panic!("unhandled T7 control {other}"),
                }
            }
            processor.prepare_block(&values);
            let start = block * T7_BLOCK;
            for &x in &input[start..start + T7_BLOCK] {
                let y = processor.process_mono_sample(x, &values);
                assert!(
                    y.is_finite(),
                    "T7 {name} produced non-finite {y} at block {block}"
                );
                peak = peak.max(y.abs());
            }
        }
        assert!(peak <= 2.0, "T7 {name} exceeded ±2.0 bound: peak {peak}");
        assert!(peak > 0.0, "T7 {name} produced only silence");
    }
}

// ---------------------------------------------------------------------------
// Explicit release sweep (T1/T2 wide coverage)
// ---------------------------------------------------------------------------

#[inline]
fn c_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

#[inline]
fn c_add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

/// Evaluate a biquad's transfer function at e^{jw} using its stored f32 coefficients
/// promoted to f64, with precomputed sin(w)/cos(w).
#[inline]
fn biquad_eval_sc(coeffs: BiquadCoeffs, sin1: f64, cos1: f64) -> (f64, f64) {
    let b0 = f64::from(coeffs.b0);
    let b1 = f64::from(coeffs.b1);
    let b2 = f64::from(coeffs.b2);
    let a1 = f64::from(coeffs.a1);
    let a2 = f64::from(coeffs.a2);
    let sin2 = 2.0 * sin1 * cos1;
    let cos2 = 2.0 * cos1 * cos1 - 1.0;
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

#[derive(Clone, Copy, Debug)]
struct SweepExtreme {
    db: f64,
    low: f32,
    high: f32,
    tone: f64,
}

struct GridSweep {
    max: SweepExtreme,
    min: SweepExtreme,
}

/// Analytic three-band sum over every legal low/high split pair at the supplied
/// tones:
/// sum = AP_high * LP2_low + HP2_low * (LP2_high + HP2_high)
/// using the repository's f32 coefficients evaluated in f64.
fn sweep_split_grid(sr: f32, tones: &[f64]) -> GridSweep {
    let q = std::f32::consts::FRAC_1_SQRT_2;
    let low_count = 481usize; // 20..=500 step 1
    let high_count = 1501usize; // 1000..=16000 step 10
    let n = tones.len();

    let trig: Vec<(f64, f64)> = tones
        .iter()
        .map(|&t| {
            let omega = 2.0 * PI * t / f64::from(sr);
            omega.sin_cos()
        })
        .collect();

    let mut low_lp2 = vec![(0.0_f64, 0.0_f64); low_count * n];
    let mut low_hp2 = vec![(0.0_f64, 0.0_f64); low_count * n];
    for li in 0..low_count {
        let freq = 20.0 + li as f32;
        let lp = BiquadCoeffs::lowpass(sr, freq, q);
        let hp = BiquadCoeffs::highpass(sr, freq, q);
        for (k, &(s, c)) in trig.iter().enumerate() {
            let l1 = biquad_eval_sc(lp, s, c);
            let l2 = c_mul(l1, l1);
            let h1 = biquad_eval_sc(hp, s, c);
            let h2 = c_mul(h1, h1);
            low_lp2[li * n + k] = l2;
            low_hp2[li * n + k] = h2;
        }
    }

    let mut hi_ap = vec![(0.0_f64, 0.0_f64); high_count * n];
    let mut hi_sum = vec![(0.0_f64, 0.0_f64); high_count * n];
    for hi in 0..high_count {
        let freq = 1000.0 + hi as f32 * 10.0;
        let lp = BiquadCoeffs::lowpass(sr, freq, q);
        let hp = BiquadCoeffs::highpass(sr, freq, q);
        let ap = BiquadCoeffs::allpass(sr, freq, q);
        for (k, &(s, c)) in trig.iter().enumerate() {
            let lp1 = biquad_eval_sc(lp, s, c);
            let hp1 = biquad_eval_sc(hp, s, c);
            let lp2 = c_mul(lp1, lp1);
            let hp2 = c_mul(hp1, hp1);
            hi_ap[hi * n + k] = biquad_eval_sc(ap, s, c);
            hi_sum[hi * n + k] = c_add(lp2, hp2);
        }
    }

    let mut max_ext = SweepExtreme {
        db: f64::NEG_INFINITY,
        low: 0.0,
        high: 0.0,
        tone: 0.0,
    };
    let mut min_ext = SweepExtreme {
        db: f64::INFINITY,
        low: 0.0,
        high: 0.0,
        tone: 0.0,
    };
    let mut max_mag = 0.0_f64;
    let mut min_mag = f64::INFINITY;

    for li in 0..low_count {
        let low = 20.0 + li as f32;
        for hi in 0..high_count {
            let high = 1000.0 + hi as f32 * 10.0;
            for k in 0..n {
                let low_term = c_mul(hi_ap[hi * n + k], low_lp2[li * n + k]);
                let high_term = c_mul(low_hp2[li * n + k], hi_sum[hi * n + k]);
                let z = c_add(low_term, high_term);
                let mag = z.0.hypot(z.1);
                if mag > max_mag {
                    max_mag = mag;
                    max_ext = SweepExtreme {
                        db: 20.0 * mag.log10(),
                        low,
                        high,
                        tone: tones[k],
                    };
                }
                if mag < min_mag {
                    min_mag = mag;
                    min_ext = SweepExtreme {
                        db: 20.0 * mag.log10(),
                        low,
                        high,
                        tone: tones[k],
                    };
                }
            }
        }
    }

    GridSweep {
        max: max_ext,
        min: min_ext,
    }
}

/// Full 1 Hz tone sweep (20..=20000) for representative low splits across every
/// legal high split. Returns the most positive and most negative magnitude errors.
fn sweep_full_tones_48k(selected_lows: &[f32]) -> GridSweep {
    let sr = 48_000.0_f32;
    let q = std::f32::consts::FRAC_1_SQRT_2;
    let tones: Vec<f64> = (20..=20_000).map(f64::from).collect();
    let n = tones.len();
    let trig: Vec<(f64, f64)> = tones
        .iter()
        .map(|&t| {
            let omega = 2.0 * PI * t / f64::from(sr);
            omega.sin_cos()
        })
        .collect();

    let mut low_lp2 = vec![(0.0_f64, 0.0_f64); selected_lows.len() * n];
    let mut low_hp2 = vec![(0.0_f64, 0.0_f64); selected_lows.len() * n];
    for (si, &low) in selected_lows.iter().enumerate() {
        let lp = BiquadCoeffs::lowpass(sr, low, q);
        let hp = BiquadCoeffs::highpass(sr, low, q);
        for (k, &(s, c)) in trig.iter().enumerate() {
            let lp1 = biquad_eval_sc(lp, s, c);
            let hp1 = biquad_eval_sc(hp, s, c);
            low_lp2[si * n + k] = c_mul(lp1, lp1);
            low_hp2[si * n + k] = c_mul(hp1, hp1);
        }
    }

    let mut max_ext = SweepExtreme {
        db: f64::NEG_INFINITY,
        low: 0.0,
        high: 0.0,
        tone: 0.0,
    };
    let mut min_ext = SweepExtreme {
        db: f64::INFINITY,
        low: 0.0,
        high: 0.0,
        tone: 0.0,
    };
    let mut max_mag = 0.0_f64;
    let mut min_mag = f64::INFINITY;

    for hi in 0..1501usize {
        let high = 1000.0 + hi as f32 * 10.0;
        let lp = BiquadCoeffs::lowpass(sr, high, q);
        let hp = BiquadCoeffs::highpass(sr, high, q);
        let ap = BiquadCoeffs::allpass(sr, high, q);
        for (k, &(s, c)) in trig.iter().enumerate() {
            let lp1 = biquad_eval_sc(lp, s, c);
            let hp1 = biquad_eval_sc(hp, s, c);
            let hi_sum = c_add(c_mul(lp1, lp1), c_mul(hp1, hp1));
            let hi_ap = biquad_eval_sc(ap, s, c);
            for (si, &low) in selected_lows.iter().enumerate() {
                let z = c_add(
                    c_mul(hi_ap, low_lp2[si * n + k]),
                    c_mul(low_hp2[si * n + k], hi_sum),
                );
                let mag = z.0.hypot(z.1);
                if mag > max_mag {
                    max_mag = mag;
                    max_ext = SweepExtreme {
                        db: 20.0 * mag.log10(),
                        low,
                        high,
                        tone: tones[k],
                    };
                }
                if mag < min_mag {
                    min_mag = mag;
                    min_ext = SweepExtreme {
                        db: 20.0 * mag.log10(),
                        low,
                        high,
                        tone: tones[k],
                    };
                }
            }
        }
    }

    GridSweep {
        max: max_ext,
        min: min_ext,
    }
}

fn check_real_flat(sr: f32, low: f32, high: f32, tone: f64, tag: &str, limit: f64) -> f64 {
    let values = split_values(low, high);
    let db = level_db_at(&values, tone, f64::from(sr));
    assert!(
        db.abs() <= limit,
        "full_sweep real render {tag} sr={sr} low={low} high={high} tone={tone}: {db:+.5} dB exceeds {limit} dB"
    );
    db
}

#[test]
#[ignore = "expensive release sweep; run with --release --ignored"]
fn full_sweep() {
    let grid_tones = [
        20.0, 21.0, 22.0, 30.0, 40.0, 41.0, 50.0, 100.0, 150.0, 200.0, 250.0, 300.0, 400.0, 500.0,
        610.0, 700.0, 1000.0, 1200.0, 1500.0, 2000.0, 2500.0, 3000.0, 3500.0, 4000.0, 4182.0,
        5000.0, 6000.0, 8000.0, 10000.0, 12000.0, 14000.0, 15960.0, 16000.0, 18000.0, 20000.0,
    ];

    let mut worst_real_db = 0.0_f64;

    for sr in [48_000.0_f32, 44_100.0, 96_000.0] {
        let grid = sweep_split_grid(sr, &grid_tones);
        let worst = if grid.max.db.abs() >= grid.min.db.abs() {
            grid.max
        } else {
            grid.min
        };
        eprintln!(
            "full_sweep grid sr={sr}: max {:+.5} dB at low={} high={} tone={}; min {:+.5} dB at low={} high={} tone={}; worst_abs={:.5}",
            grid.max.db,
            grid.max.low,
            grid.max.high,
            grid.max.tone,
            grid.min.db,
            grid.min.low,
            grid.min.high,
            grid.min.tone,
            worst.db.abs()
        );
        // T1's <=0.10 dB target is at 48 kHz (and 44.1 kHz passes it too). At 96 kHz
        // the f32 coefficient quantization of the low LR4 split itself (low <= 41 Hz,
        // ~20 Hz tones: LP2+HP2 magnitude ~-0.37 dB) dominates; log it separately with
        // a bound just above that known f32 corner rather than masking it.
        let limit = if (sr - 96_000.0).abs() < 1.0 {
            0.40
        } else {
            0.10
        };
        assert!(
            grid.max.db.abs() <= limit && grid.min.db.abs() <= limit,
            "full_sweep model sr={sr} exceeded {limit} dB (max {:+.5}, min {:+.5})",
            grid.max.db,
            grid.min.db
        );

        // Cross-check the analytic extrema with real renders through the processor.
        let db_max = check_real_flat(
            sr,
            grid.max.low,
            grid.max.high,
            grid.max.tone,
            "grid max",
            limit,
        );
        let db_min = check_real_flat(
            sr,
            grid.min.low,
            grid.min.high,
            grid.min.tone,
            "grid min",
            limit,
        );
        eprintln!(
            "full_sweep real extrema sr={sr}: max {:+.5} dB, min {:+.5} dB (bound {limit} dB)",
            db_max, db_min
        );
        worst_real_db = worst_real_db.max(db_max.abs()).max(db_min.abs());
    }

    // Full 1 Hz tone sweep at 48 kHz over representative low splits (extremes and
    // corners) across every high split.
    let full_tones = sweep_full_tones_48k(&[20.0, 21.0, 22.0, 41.0, 200.0, 500.0]);
    eprintln!(
        "full_sweep 1Hz tones 48k lows=[20,21,22,41,200,500] highs=1000..16000/10: max {:+.5} dB at low={} high={} tone={}; min {:+.5} dB at low={} high={} tone={}",
        full_tones.max.db,
        full_tones.max.low,
        full_tones.max.high,
        full_tones.max.tone,
        full_tones.min.db,
        full_tones.min.low,
        full_tones.min.high,
        full_tones.min.tone
    );
    assert!(
        full_tones.max.db.abs() <= 0.10 && full_tones.min.db.abs() <= 0.10,
        "full_sweep 1 Hz tone sweep exceeded 0.10 dB"
    );
    for ext in [full_tones.max, full_tones.min] {
        let db = check_real_flat(48_000.0, ext.low, ext.high, ext.tone, "1Hz extrema", 0.10);
        worst_real_db = worst_real_db.max(db.abs());
    }

    // Real-render boundary matrix (including close splits and f32 corners).
    let pairs = [
        (20.0_f32, 1_000.0_f32),
        (20.0, 4_000.0),
        (20.0, 16_000.0),
        (41.0, 15_960.0),
        (200.0, 1_000.0),
        (200.0, 4_000.0),
        (500.0, 1_000.0),
        (500.0, 16_000.0),
    ];
    let real_tones = [
        20.0, 21.0, 41.0, 100.0, 200.0, 500.0, 610.0, 1_000.0, 2_000.0, 4_000.0, 4_182.0, 8_000.0,
        15_960.0, 16_000.0, 20_000.0,
    ];
    let mut real_worst = (0.0_f64, 0.0_f32, 0.0_f32, 0.0_f64);
    for &(low, high) in &pairs {
        for &tone in &real_tones {
            let db = check_real_flat(48_000.0, low, high, tone, "boundary", 0.10);
            worst_real_db = worst_real_db.max(db.abs());
            if db.abs() > real_worst.0.abs() {
                real_worst = (db, low, high, tone);
            }
        }
    }
    eprintln!(
        "full_sweep real renders 48k boundary worst {:+.5} dB at low={} high={} tone={}",
        real_worst.0, real_worst.1, real_worst.2, real_worst.3
    );

    // T2 wide tone sweep: neutral Mix 50% matches wet within 0.001 dB, Mix 0/100
    // and corrected wet stay within 0.10 dB, and neutral Delta cancels.
    let wet_values = base_values();
    let mut mix50 = base_values();
    mix50.mix = 0.5;
    let mut mix0 = base_values();
    mix0.mix = 0.0;
    let mut delta_values = base_values();
    delta_values.delta = true;

    let mut t2_tones: Vec<f64> = (20..=20_000).step_by(250).map(f64::from).collect();
    t2_tones.extend_from_slice(&T2_TONES);
    t2_tones.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t2_tones.dedup();
    let mut worst_mix_delta = 0.0_f64;
    let mut worst_delta_residual = 0.0_f32;
    for &tone in &t2_tones {
        let wet = level_db_at(&wet_values, tone, 48_000.0);
        let half = level_db_at(&mix50, tone, 48_000.0);
        let db0 = level_db_at(&mix0, tone, 48_000.0);
        let db100 = wet;
        assert!(
            wet.abs() <= 0.10,
            "full_sweep T2 wet tone {tone}: {wet:+.5}"
        );
        assert!(
            (half - wet).abs() <= 0.001,
            "full_sweep T2 mix50 tone {tone}: {half:+.5} vs wet {wet:+.5}"
        );
        assert!(
            half.abs() <= 0.10,
            "full_sweep T2 mix50 tone {tone}: {half:+.5}"
        );
        assert!(
            db0.abs() <= 0.10,
            "full_sweep T2 mix0 tone {tone}: {db0:+.5}"
        );
        assert!(
            db100.abs() <= 0.10,
            "full_sweep T2 wet tone {tone}: {db100:+.5}"
        );
        worst_mix_delta = worst_mix_delta.max((half - wet).abs());

        let input = sine_at(96_000, tone, 0.1, 48_000.0);
        let peak = residual_peak(&delta_values, &input);
        worst_delta_residual = worst_delta_residual.max(peak);
        assert!(
            peak <= 1e-6,
            "full_sweep T2 neutral Delta tone {tone}: residual {peak}"
        );
    }
    assert!(
        worst_mix_delta <= 0.001,
        "mix50-vs-wet drift {worst_mix_delta}"
    );
    eprintln!(
        "full_sweep T2: {} tones, worst |mix50-wet| {:.3e} dB, worst neutral Delta residual {:.3e}, worst real wet error {:.5} dB",
        t2_tones.len(),
        worst_mix_delta,
        worst_delta_residual,
        worst_real_db
    );
}
