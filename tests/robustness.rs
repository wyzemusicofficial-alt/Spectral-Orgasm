//! Robustness tests for hostile sample values.
//!
//! The chain must never panic, and its output must be finite and inside the documented
//! ±2.0 final ceiling even when fed NaN, infinities, huge values, or denormals. These
//! inputs cannot occur in normal audio, but a broken host, a rogue automation source, or
//! an upstream plugin can produce them.

use spectral_orgasm::dsp::chain::{
    BandValues, ClipParams, CombParams, ProcessingValues, SpectralProcessor,
};

fn base_values() -> ProcessingValues {
    let band = |delay_ms: f32| BandValues {
        attack: 0.0,
        sustain: 0.0,
        gain: 1.0,
        fast_attack_mult: 1.0,
        fast_release_mult: 1.0,
        slow_attack_mult: 4.0,
        slow_release_mult: 4.0,
        pump: 0.0,
        comb: CombParams {
            delay_ms,
            feedback: 0.5,
            mix: 0.5,
        },
    };
    ProcessingValues {
        input_gain: 1.0,
        output_gain: 1.0,
        mix: 1.0,
        bands: [band(5.0), band(3.0), band(1.5)],
        low_freq: 200.0,
        high_freq: 4000.0,
        env_attack_ms: 5.0,
        env_release_ms: 50.0,
        env_time_scale: 1.0,
        env_slow_scale: 1.0,
        env_curve: 0.0,
        stereo_mode: 0,
        stereo_link: 0.0,
        oversample: 0,
        web_mode: false,
        delta: false,
        safety_clip: false,
        dc_blocker: false,
        clip: ClipParams::default(),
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
        for (stereo_mode, stereo_link) in [(0_u8, 0.0_f32), (1, 1.0), (2, 0.0)] {
            for oversample in [0_u8, 1, 2] {
                for soft in [false, true] {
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
                        values.stereo_mode = stereo_mode;
                        values.stereo_link = stereo_link;
                        values.oversample = oversample;
                        values.web_mode = web;
                        values.delta = delta;
                        values.safety_clip = safety || soft;
                        values.dc_blocker = dc;
                        values.clip = if soft {
                            ClipParams::from_db(true, -6.0, 6.0, -1.0)
                        } else {
                            ClipParams::default()
                        };
                        processor.prepare_block(&values);

                        for (index, input) in inputs.iter().copied().enumerate() {
                            let label = format!(
                        "stereo mix={mix_index} oversample={oversample} soft={soft} stereo={stereo_mode}/{stereo_link} mode={mode_index} input={index} value={input}"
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
        }
    }
}

#[test]
fn hostile_inputs_are_finite_and_clamped_mono() {
    let sr = 44_100.0;
    let mut processor = SpectralProcessor::new(sr);
    let inputs = hostile_inputs();

    for (stereo_mode, stereo_link) in [(0_u8, 0.0_f32), (1, 1.0), (2, 0.0)] {
        for oversample in [0_u8, 1, 2] {
            for soft in [false, true] {
                for (web, delta, safety, dc) in [
                    (false, false, false, false),
                    (true, false, false, false),
                    (false, true, false, false),
                    (false, false, true, false),
                    (false, false, false, true),
                    (true, true, true, true),
                ] {
                    let mut values = base_values();
                    values.stereo_mode = stereo_mode;
                    values.stereo_link = stereo_link;
                    values.oversample = oversample;
                    values.web_mode = web;
                    values.delta = delta;
                    values.safety_clip = safety || soft;
                    values.dc_blocker = dc;
                    values.clip = if soft {
                        ClipParams::from_db(true, -6.0, 6.0, -1.0)
                    } else {
                        ClipParams::default()
                    };
                    processor.prepare_block(&values);

                    for (index, input) in inputs.iter().copied().enumerate() {
                        for _ in 0..32 {
                            let output = processor.process_mono_sample(input, &values);
                            assert_sane(
                            &format!(
                                "mono oversample={oversample} stereo={stereo_mode}/{stereo_link} soft={soft} web={web} delta={delta} safety={safety} dc={dc} input={index} value={input}"
                            ),
                            output,
                        );
                        }
                    }
                }
            }
        }
    }
}
