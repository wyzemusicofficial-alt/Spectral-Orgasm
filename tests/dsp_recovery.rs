//! DSP acceptance tests - T3 (D1): recovery after invalid / overflow / NaN samples.

use spectral_orgasm::dsp::chain::{ProcessingValues, SpectralProcessor};
use spectral_orgasm::dsp::transientshaper::TransientProcessor;

mod common;
use common::{base_values, render_stereo, sine, SR};

fn render_mono(values: &ProcessingValues, input: &[f32]) -> Vec<f32> {
    let mut processor = SpectralProcessor::new(SR);
    processor.prepare_block(values);
    input
        .iter()
        .map(|&sample| processor.process_mono_sample(sample, values))
        .collect()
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
