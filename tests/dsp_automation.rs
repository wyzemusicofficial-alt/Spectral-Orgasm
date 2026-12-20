//! DSP acceptance tests - T7: automation characterization (no general smoothing).

use spectral_orgasm::dsp::chain::SpectralProcessor;

mod common;
use common::{base_values, cosine_at, SR};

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
                    "low_attack" => values.bands[0].attack = if high { 12.0 } else { -12.0 },
                    "low_sustain" => values.bands[0].sustain = if high { 12.0 } else { -12.0 },
                    "mid_gain" => values.bands[1].gain = if high { 2.0 } else { 0.5 },
                    "high_gain" => values.bands[2].gain = if high { 2.0 } else { 0.5 },
                    "env_attack_release" => {
                        if high {
                            values.env_attack_ms = 0.1;
                            values.env_release_ms = 10.0;
                        } else {
                            values.env_attack_ms = 100.0;
                            values.env_release_ms = 500.0;
                        }
                    }
                    "web_low_delay" => {
                        values.bands[0].comb.delay_ms = if high { 50.0 } else { 0.1 }
                    }
                    "web_low_feedback" => {
                        values.bands[0].comb.feedback = if high { 0.95 } else { -0.95 }
                    }
                    "web_low_mix" => values.bands[0].comb.mix = if high { 1.0 } else { 0.0 },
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
