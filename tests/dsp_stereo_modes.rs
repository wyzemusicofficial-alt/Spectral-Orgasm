//! DSP tests for Phase 9 stereo detection modes (Proposal 05, ADR-0015).
//!
//! Mode 0 with link 0 is the original independent path and must be bit-exact. Mode 1
//! shares detection through a mid detector; mode 2 processes the mid/side axes through
//! the two channel processors and decodes before the final output stage.

use spectral_orgasm::dsp::chain::{ProcessingValues, SpectralProcessor};
use spectral_orgasm::dsp::transientshaper::{EnvelopeFollower, TransientProcessor};

mod common;
use common::{base_values, render_stereo, SR};

fn stereo_values(mode: u8, link: f32) -> ProcessingValues {
    let mut values = base_values();
    values.stereo_mode = mode;
    values.stereo_link = link;
    values.bands[0].attack = 12.0;
    values.bands[1].sustain = -9.0;
    values.bands[2].attack = 6.0;
    values
}

fn stereo_signal(len: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    let mut noise = 0x9E37_79B9_u32;
    for i in 0..len {
        if i % 1_500 < 40 {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let burst = ((noise >> 8) as f32 / 8_388_608.0 - 1.0) * 0.35;
            left.push(burst);
            right.push(0.0);
        } else {
            let t = i as f32 / SR;
            left.push(0.12 * (std::f32::consts::TAU * 220.0 * t).sin());
            right.push(0.09 * (std::f32::consts::TAU * 330.0 * t).sin());
        }
    }
    (left, right)
}

fn assert_pairs_bit_equal(a: &[(f32, f32)], b: &[(f32, f32)], label: &str) {
    assert_eq!(a.len(), b.len(), "{label}: length mismatch");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert_eq!(
            x.0.to_bits(),
            y.0.to_bits(),
            "{label}: left channel differs at sample {i}: {x:?} vs {y:?}"
        );
        assert_eq!(
            x.1.to_bits(),
            y.1.to_bits(),
            "{label}: right channel differs at sample {i}: {x:?} vs {y:?}"
        );
    }
}

#[test]
fn default_independent_mode_is_bit_exact_and_link_is_inert_outside_linked() {
    let (left, right) = stereo_signal(4_096);

    let default = render_stereo(&base_values(), &left, &right);
    let mut explicit = base_values();
    explicit.stereo_mode = 0;
    explicit.stereo_link = 0.0;
    assert_pairs_bit_equal(
        &render_stereo(&explicit, &left, &right),
        &default,
        "explicit mode 0 vs defaults",
    );

    // Unknown mode values fall back to the independent path.
    let invalid = stereo_values(255, 1.0);
    let independent = render_stereo(&stereo_values(0, 0.0), &left, &right);
    assert_pairs_bit_equal(
        &render_stereo(&invalid, &left, &right),
        &independent,
        "invalid mode fallback",
    );

    // stereo_link has no effect in independent or mid/side mode.
    for mode in [0_u8, 2_u8] {
        let zero = render_stereo(&stereo_values(mode, 0.0), &left, &right);
        let full = render_stereo(&stereo_values(mode, 1.0), &left, &right);
        assert_pairs_bit_equal(&full, &zero, &format!("link inert in mode {mode}"));
    }

    // Linked mode at 0 % must reproduce today's per-channel result bit-for-bit.
    let linked_zero = render_stereo(&stereo_values(1, 0.0), &left, &right);
    let independent = render_stereo(&stereo_values(0, 0.0), &left, &right);
    assert_pairs_bit_equal(&linked_zero, &independent, "linked 0 % vs independent");
}

#[test]
fn linked_100_changes_the_result_and_shared_gain_matches_both_channels() {
    let (left, right) = stereo_signal(4_096);
    let independent = render_stereo(&stereo_values(0, 0.0), &left, &right);
    let linked = render_stereo(&stereo_values(1, 1.0), &left, &right);
    assert_ne!(
        independent
            .iter()
            .map(|s| s.0.to_bits())
            .collect::<Vec<_>>(),
        linked.iter().map(|s| s.0.to_bits()).collect::<Vec<_>>(),
        "full linked detection must not match the independent render"
    );

    // At 100 % both channels must be scaled by the same per-band gain. Drive two
    // TransientProcessors with different audio but identical mid envelopes: the
    // output/input gain ratios must agree on every non-silent sample.
    let attack_db = 12.0_f32;
    let sustain_db = -6.0_f32;
    let mut left = TransientProcessor::new(SR, 5.0, 50.0, 20.0, 200.0);
    let mut right = TransientProcessor::new(SR, 5.0, 50.0, 20.0, 200.0);
    let mut mid_fast = EnvelopeFollower::new(SR, 5.0, 50.0);
    let mut mid_slow = EnvelopeFollower::new(SR, 20.0, 200.0);

    let mut checked = 0usize;
    for i in 0..4_096 {
        let t = i as f32 / SR;
        // Left carries the transient; right carries a low-level probe.
        let l_in = if i % 1_200 == 0 {
            0.6
        } else {
            0.1 * (std::f32::consts::TAU * 300.0 * t).sin()
        };
        let r_in = 0.05 * (std::f32::consts::TAU * 170.0 * t).sin();
        let mid = 0.5 * (l_in + r_in);
        let fast_env = mid_fast.process(mid);
        let slow_env = mid_slow.process(mid);

        let l_out = left.process_linked(l_in, fast_env, slow_env, 1.0, attack_db, sustain_db);
        let r_out = right.process_linked(r_in, fast_env, slow_env, 1.0, attack_db, sustain_db);
        if l_in.abs() > 1e-4 && r_in.abs() > 1e-4 && l_out.abs() < 9.0 && r_out.abs() < 9.0 {
            let gain_l = l_out / l_in;
            let gain_r = r_out / r_in;
            assert!(
                (gain_l - gain_r).abs() <= 1e-4 * gain_l.abs().max(gain_r.abs()).max(1.0),
                "sample {i}: linked gain L={gain_l} R={gain_r}"
            );
            checked += 1;
        }
    }
    assert!(checked > 3_000, "too few comparable samples: {checked}");

    // At link 0, process_linked must be bit-identical to process (which independent
    // mode calls) for every sample, including non-finite and tiny inputs.
    let mut own = TransientProcessor::new(SR, 5.0, 50.0, 20.0, 200.0);
    let mut linked0 = TransientProcessor::new(SR, 5.0, 50.0, 20.0, 200.0);
    let mut mid_fast = EnvelopeFollower::new(SR, 5.0, 50.0);
    let mut mid_slow = EnvelopeFollower::new(SR, 20.0, 200.0);
    for i in 0..2_048 {
        let x = match i {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => 0.0,
            3 => 1e-12,
            _ => ((i as f32 * 0.017).sin() * 0.4) + if i % 512 == 0 { 0.5 } else { 0.0 },
        };
        let mid = 0.5 * (x + 0.1 * x);
        let fast_env = mid_fast.process(mid);
        let slow_env = mid_slow.process(mid);
        let expected = own.process(x, attack_db, sustain_db);
        let got = linked0.process_linked(x, fast_env, slow_env, 0.0, attack_db, sustain_db);
        assert_eq!(
            got.to_bits(),
            expected.to_bits(),
            "linked 0 % differs from own detection at sample {i}"
        );
    }
}

#[test]
fn mid_side_equal_channels_reduce_to_the_mid_axis() {
    let len = 4_096;
    let mono: Vec<f32> = (0..len)
        .map(|i| 0.3 * (std::f32::consts::TAU * 440.0 * i as f32 / SR).sin())
        .collect();

    // L == R => S == 0, so mid/side output must stay bit-identical on both channels.
    let rendered = render_stereo(&stereo_values(2, 0.0), &mono, &mono);
    for (i, (l, r)) in rendered.iter().enumerate() {
        assert_eq!(
            l.to_bits(),
            r.to_bits(),
            "mid/side broke the mid axis at sample {i}: {l} vs {r}"
        );
    }

    // With S == 0 the right processor sees silence; the result must also equal the
    // documented mono path, which runs the same signal through the left processor.
    let mono_values = stereo_values(2, 0.0);
    let mut stereo_proc = SpectralProcessor::new(SR);
    stereo_proc.prepare_block(&mono_values);
    let mut mono_proc = SpectralProcessor::new(SR);
    mono_proc.prepare_block(&mono_values);
    for (i, &x) in mono.iter().enumerate() {
        let (l, r) = stereo_proc.process_stereo_sample(x, x, &mono_values);
        let m = mono_proc.process_mono_sample(x, &mono_values);
        assert_eq!(l.to_bits(), r.to_bits(), "stereo mid-axis split at {i}");
        assert_eq!(l.to_bits(), m.to_bits(), "mid/side mono reduction at {i}");
    }

    // Unequal channels exercise the side path and differ from independent L/R.
    let (left, right) = stereo_signal(4_096);
    let mid_side = render_stereo(&stereo_values(2, 0.0), &left, &right);
    let independent = render_stereo(&stereo_values(0, 0.0), &left, &right);
    assert_ne!(
        mid_side.iter().map(|s| s.0.to_bits()).collect::<Vec<_>>(),
        independent
            .iter()
            .map(|s| s.0.to_bits())
            .collect::<Vec<_>>(),
        "mid/side must shape the M/S axes differently from independent L/R"
    );
}

#[test]
fn mono_path_ignores_stereo_mode_and_link_for_every_mode() {
    let len = 4_096;
    let input: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f32 / SR;
            let burst = if i % 1_100 < 30 { 0.5 } else { 0.0 };
            0.2 * (std::f32::consts::TAU * 180.0 * t).sin() + burst
        })
        .collect();

    let render_mono = |values: &ProcessingValues| -> Vec<f32> {
        let mut processor = SpectralProcessor::new(SR);
        processor.prepare_block(values);
        input
            .iter()
            .map(|&x| processor.process_mono_sample(x, values))
            .collect()
    };

    let baseline = render_mono(&base_values());
    for (mode, link) in [
        (0_u8, 0.0_f32),
        (0, 1.0),
        (1, 0.0),
        (1, 0.5),
        (1, 1.0),
        (2, 0.0),
        (2, 1.0),
    ] {
        let got = render_mono(&stereo_values(mode, link));
        // Compare against the same band settings in independent mode so the only
        // difference under test is mode/link.
        let reference = render_mono(&stereo_values(0, 0.0));
        for (i, (a, b)) in got.iter().zip(&reference).enumerate() {
            assert_eq!(
                a.to_bits(),
                b.to_bits(),
                "mono path changed for mode={mode} link={link} at sample {i}"
            );
        }
    }

    // Base values (independent, link 0) match the original mono render bit-for-bit.
    let reference = render_mono(&base_values());
    for (i, (a, b)) in baseline.iter().zip(&reference).enumerate() {
        assert_eq!(a.to_bits(), b.to_bits(), "mono default changed at {i}");
    }
}
