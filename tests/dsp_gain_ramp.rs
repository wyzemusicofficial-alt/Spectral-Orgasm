//! DSP acceptance tests - T9 (D6): mute at the bottom of In/Out gain + anti-click ramp.

use std::f64::consts::PI;

use spectral_orgasm::dsp::chain::{ProcessingValues, SpectralProcessor};

mod common;
use common::{base_values, cosine_at, max_abs, render_mono_at, render_stereo, sine_at, SR};

// ---------------------------------------------------------------------------
// T9 (D6): mute at the bottom of In/Out gain + anti-click ramp
// ---------------------------------------------------------------------------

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
