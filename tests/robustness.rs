//! Robustness tests for hostile sample values.
//!
//! The chain must never panic, and its output must be finite and inside the documented
//! ±2.0 final ceiling even when fed NaN, infinities, huge values, or denormals. These
//! inputs cannot occur in normal audio, but a broken host, a rogue automation source, or
//! an upstream plugin can produce them.

use spectral_orgasm::dsp::chain::{CombParams, ProcessingValues, SpectralProcessor};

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

fn hostile_inputs() -> [f32; 9] {
    [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e30,
        -1.0e30,
        1.0e-30,
        -1.0e-30,
        f32::MIN_POSITIVE,
        0.0,
    ]
}

fn assert_sane(label: &str, sample: f32) {
    assert!(sample.is_finite(), "{label}: non-finite output {sample}");
    assert!(
        sample.abs() <= 2.0,
        "{label}: output {sample} exceeds the ±2.0 ceiling"
    );
}

#[test]
fn hostile_inputs_are_finite_and_clamped_stereo() {
    let sr = 48_000.0;
    let mut processor = SpectralProcessor::new(sr);
    let inputs = hostile_inputs();

    for (mix_index, mix) in [0.0_f32, 0.5, 1.0].into_iter().enumerate() {
        for (mode_index, (web, delta, safety, dc)) in [
            (false, false, false, false),
            (true, false, false, false),
            (false, true, false, false),
            (false, false, true, false),
            (false, false, false, true),
            (true, true, true, true),
        ]
        .into_iter()
        .enumerate()
        {
            let mut values = base_values();
            values.mix = mix;
            values.web_mode = web;
            values.delta = delta;
            values.safety_clip = safety;
            values.dc_blocker = dc;
            processor.prepare_block(&values);

            for (index, input) in inputs.iter().copied().enumerate() {
                let label = format!(
                    "stereo mix={mix_index} mode={mode_index} input={index} value={input}"
                );
                for _ in 0..32 {
                    let (left, right) =
                        processor.process_stereo_sample(input, input * 0.7, &values);
                    assert_sane(&format!("{label} L"), left);
                    assert_sane(&format!("{label} R"), right);
                }
            }
        }
    }
}

#[test]
fn hostile_inputs_are_finite_and_clamped_mono() {
    let sr = 44_100.0;
    let mut processor = SpectralProcessor::new(sr);
    let inputs = hostile_inputs();

    for (web, delta, safety, dc) in [
        (false, false, false, false),
        (true, false, false, false),
        (false, true, false, false),
        (false, false, true, false),
        (false, false, false, true),
        (true, true, true, true),
    ] {
        let mut values = base_values();
        values.web_mode = web;
        values.delta = delta;
        values.safety_clip = safety;
        values.dc_blocker = dc;
        processor.prepare_block(&values);

        for (index, input) in inputs.iter().copied().enumerate() {
            for _ in 0..32 {
                let output = processor.process_mono_sample(input, &values);
                assert_sane(
                    &format!(
                        "mono web={web} delta={delta} safety={safety} dc={dc} input={index} value={input}"
                    ),
                    output,
                );
            }
        }
    }
}
