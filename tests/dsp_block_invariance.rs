//! DSP acceptance tests - T4: block invariance for static settings and aligned events.

use std::f64::consts::PI;

use spectral_orgasm::dsp::chain::{ProcessingValues, SpectralProcessor};

mod common;
use common::{base_values, SR};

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
        v.bands[0].attack = 6.0;
        v.bands[1].sustain = -4.0;
        v.bands[2].attack = 3.0;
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
    v.bands[0].attack = 6.0;
    v.bands[2].sustain = -3.0;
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
