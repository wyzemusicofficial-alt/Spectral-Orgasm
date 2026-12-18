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

    let run_zeros = |processor: &mut SpectralProcessor, values: &mut ProcessingValues, blocks: usize| {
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

fn render_live(
    modes: &[bool],
    block: usize,
    input: &[f32],
) -> Vec<f32> {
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
        (44_100.0_f64, 500.0_f32, 1000.0_f32, &[500.0, 610.0, 1000.0][..]),
        (44_100.0, 200.0, 4000.0, &[200.0, 4000.0]),
        (96_000.0, 500.0, 1000.0, &[500.0, 610.0, 1000.0]),
        (96_000.0, 200.0, 4000.0, &[200.0, 4000.0]),
    ] {
        let values = split_values(low, high);
        for &tone in tones {
            let db = measure_flat(&values, tone, sr, "rate");
            if db.abs() > 0.10 {
                failures.push(format!("sr={sr} low={low} high={high} tone={tone}: {db:+.5} dB"));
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
    50.0, 100.0, 150.0, 175.0, 195.0, 200.0, 225.0, 250.0, 400.0, 1000.0, 2000.0,
    3500.0, 4000.0, 4182.0, 4250.0, 4500.0, 8000.0, 16000.0,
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
        assert!(db0.abs() <= 0.10, "Mix 0% tone {tone}: {db0:+.5} dB not flat");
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
