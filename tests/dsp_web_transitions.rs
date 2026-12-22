//! DSP acceptance tests - T5 (D2): Web mode stale-history and toggle transitions.

use spectral_orgasm::dsp::chain::{BandValues, CombParams, ProcessingValues, SpectralProcessor};

mod common;
use common::{base_values, sine, SR};

// ---------------------------------------------------------------------------
// T5 (D2): Web mode stale-history and toggle transitions
// ---------------------------------------------------------------------------

fn web_values(delays: [f32; 3], feedback: f32, mix: f32) -> ProcessingValues {
    let mut values = base_values();
    values.web_mode = true;
    values.bands = [
        BandValues {
            comb: CombParams {
                delay_ms: delays[0],
                feedback,
                mix,
            },
            ..values.bands[0]
        },
        BandValues {
            comb: CombParams {
                delay_ms: delays[1],
                feedback,
                mix,
            },
            ..values.bands[1]
        },
        BandValues {
            comb: CombParams {
                delay_ms: delays[2],
                feedback,
                mix,
            },
            ..values.bands[2]
        },
    ];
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
