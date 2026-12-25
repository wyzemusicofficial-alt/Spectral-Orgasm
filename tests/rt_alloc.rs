//! Real-time allocation guard for the DSP chain.
//!
//! The test installs a global allocator that counts allocations made on the test thread.
//! It warms up the processor, then runs many blocks of `prepare_block` + per-sample
//! processing while mutating parameters and toggling modes. Any allocation on the test
//! thread during that window is a failure.
//!
//! Most tests here exercise `SpectralProcessor` directly.
//! `plugin_process_is_allocation_free` also covers the wrapper code in
//! `SpectralOrgasm::process()` (parameter reads, latency report, sample iteration, rtrb
//! push), using a stand-in host; it does not cover the CLAP/VST3 wrappers themselves.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use spectral_orgasm::dsp::chain::{
    BandValues, ClipParams, CombParams, ProcessingValues, SpectralProcessor,
};

#[path = "common/plugin_host.rs"]
mod plugin_host;

use plugin_host::HostedPlugin;

struct TrackingAllocator;

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_alloc();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note_alloc();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_alloc();
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: TrackingAllocator = TrackingAllocator;

fn note_alloc() {
    let tracking = TRACKING.try_with(Cell::get).unwrap_or(false);
    if tracking {
        let _ = ALLOCS.try_with(|count| count.set(count.get() + 1));
    }
}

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

#[test]
fn dsp_chain_is_allocation_free_after_prepare() {
    let sample_rate = 48_000.0_f32;
    let mut processor = SpectralProcessor::new(sample_rate);
    let mut values = base_values();

    // Warm up: coefficient tables, envelope state, comb buffers, and any lazy state must
    // be initialized before the measured window.
    processor.prepare_block(&values);
    for i in 0..256 {
        let sample = (i as f32 * 0.01).sin() * 0.25;
        let _ = processor.process_stereo_sample(sample, sample * 0.9, &values);
    }

    ALLOCS.with(|count| count.set(0));
    TRACKING.with(|tracking| tracking.set(true));

    for block in 0..128 {
        match block % 8 {
            0 => {
                values.bands[0].attack = 6.0;
                values.bands[1].sustain = -6.0;
                values.bands[2].attack = 3.0;
                values.web_mode = true;
                values.solo = [true, false, false];
            }
            1 => {
                values.delta = true;
                values.web_mode = false;
                values.solo = [false; 3];
                values.bypass = [false, true, false];
            }
            2 => {
                values.delta = false;
                values.safety_clip = true;
                values.clip = ClipParams::from_db(true, -6.0, 6.0, -1.0);
                values.bypass = [false; 3];
            }
            3 => {
                values.safety_clip = false;
                values.clip = ClipParams::default();
                values.dc_blocker = true;
            }
            4 => {
                values.dc_blocker = false;
                values.low_freq = 120.0;
                values.high_freq = 6_000.0;
            }
            5 => {
                values.low_freq = 300.0;
                values.high_freq = 2_500.0;
                values.web_mode = true;
                values.bands[0].comb.delay_ms = 1.25;
                values.bands[1].comb.delay_ms = 12.0;
                values.bands[2].comb.delay_ms = 49.0;
            }
            6 => {
                values.bands[0].comb.feedback = -0.9;
                values.bands[1].comb.feedback = 0.9;
                values.bands[2].comb.feedback = 0.0;
                values.bands[0].comb.mix = 0.0;
                values.bands[1].comb.mix = 1.0;
            }
            7 => {
                values.web_mode = false;
                values.delta = false;
                values.mix = 0.5;
                // Sweep both gains to the true-mute minimum and back across cycles.
                // Also mutate global envelope shaping (incl. curve 0/1) to prove no allocs.
                if block % 16 == 7 {
                    values.input_gain = 0.0;
                    values.output_gain = 0.0;
                    values.env_time_scale = 0.25;
                    values.env_slow_scale = 0.5;
                    values.env_curve = 1.0;
                } else {
                    values.input_gain = 2.0;
                    values.output_gain = 0.5;
                    values.env_time_scale = 4.0;
                    values.env_slow_scale = 4.0;
                    values.env_curve = 0.0;
                }
            }
            _ => unreachable!(),
        }

        processor.prepare_block(&values);

        for i in 0..64 {
            let mut sample = (i as f32 * 0.1).sin() * 0.3;
            let mut right = sample * 0.8;
            // Hostile samples inside the tracked window must recover allocation-free.
            if block % 11 == 3 && i == 17 {
                sample = match (block / 11) % 5 {
                    0 => f32::NAN,
                    1 => f32::INFINITY,
                    2 => f32::NEG_INFINITY,
                    3 => 1.0e30,
                    _ => f32::MAX,
                };
            }
            if block % 11 == 4 && i == 19 {
                right = f32::NAN;
            }
            if block % 2 == 0 {
                let _ = processor.process_stereo_sample(sample, right, &values);
            } else {
                let _ = processor.process_mono_sample(sample, &values);
            }
        }
    }

    TRACKING.with(|tracking| tracking.set(false));
    let allocations = ALLOCS.with(Cell::get);

    assert_eq!(
        allocations, 0,
        "DSP chain allocated {allocations} time(s) after prepare; the real-time path must be allocation-free"
    );
}

#[test]
fn dsp_rapid_reversals_mute_sweeps_and_compensation_are_allocation_free() {
    let mut processor = SpectralProcessor::new(48_000.0);
    let mut values = base_values();

    // Warm up every lazy path before tracking.
    values.web_mode = true;
    values.input_gain = 1.0;
    values.output_gain = 1.0;
    processor.prepare_block(&values);
    for i in 0..512 {
        let x = (i as f32 * 0.05).sin() * 0.1;
        let _ = processor.process_stereo_sample(x, x * 0.5, &values);
    }

    ALLOCS.with(|count| count.set(0));
    TRACKING.with(|tracking| tracking.set(true));

    let mut x;
    for step in 0..4096usize {
        // Alternate mono and stereo sample paths.
        let mono = step % 2 == 0;
        // Rapid Web reversals every sample; gain targets reverse every 8 samples,
        // sweeping both gains through the true-mute minimum and back.
        values.web_mode = (step / 3) % 2 == 0;
        values.delta = (step / 7) % 2 == 0;
        values.dc_blocker = (step / 11) % 2 == 0;
        values.safety_clip = (step / 13) % 2 == 0;
        values.clip = if (step / 41) % 2 == 0 {
            ClipParams::from_db(true, -6.0, 6.0, -1.0)
        } else {
            ClipParams::from_db(true, 0.0, 12.0, 0.0)
        };
        values.solo = [(step / 17) % 2 == 0, false, (step / 19) % 2 == 0];
        values.bypass = [false, (step / 23) % 2 == 0, false];
        values.mix = if (step / 29) % 2 == 0 { 0.0 } else { 1.0 };
        // Global envelope shaping sweep (curve 0/1 included).
        values.env_time_scale = if (step / 43) % 2 == 0 { 0.5 } else { 2.0 };
        values.env_slow_scale = if (step / 47) % 2 == 0 { 0.5 } else { 2.0 };
        values.env_curve = if (step / 53) % 2 == 0 { 0.0 } else { 1.0 };
        // Compensation: move both splits across their legal range so the low-band
        // all-pass and LR4 coefficient tables refresh continuously.
        values.low_freq = if (step / 31) % 2 == 0 { 20.0 } else { 500.0 };
        values.high_freq = if (step / 37) % 2 == 0 {
            1_000.0
        } else {
            16_000.0
        };

        if step % 8 == 0 {
            let phase = (step / 8) % 4;
            values.input_gain = match phase {
                0 => 1.0,
                1 => 0.0,
                2 => 2.0,
                _ => 1.0,
            };
            values.output_gain = match phase {
                0 => 1.0,
                1 => 0.0,
                2 => 0.5,
                _ => 1.0,
            };
            processor.prepare_block(&values);
        }

        x = if step % 97 == 0 {
            match (step / 97) % 6 {
                0 => f32::NAN,
                1 => f32::INFINITY,
                2 => f32::NEG_INFINITY,
                3 => 1.0e30,
                4 => f32::MAX,
                _ => -1.0e30,
            }
        } else {
            (step as f32 * 0.01).sin() * 0.1
        };

        if mono {
            let _ = processor.process_mono_sample(x, &values);
        } else {
            let _ = processor.process_stereo_sample(x, x * 0.7, &values);
        }
    }

    TRACKING.with(|tracking| tracking.set(false));
    let allocations = ALLOCS.with(Cell::get);
    assert_eq!(
        allocations, 0,
        "rapid reversal/mute/compensation sweep allocated {allocations} time(s)"
    );
}

#[test]
fn oversample_factor_switch_is_allocation_free() {
    let mut processor = SpectralProcessor::new(48_000.0);
    let mut values = base_values();
    values.bands[0].attack = 9.0;
    values.bands[1].sustain = -6.0;
    values.bands[2].attack = 3.0;
    values.web_mode = true;

    // Warm every factor, including the invalid fallback value, before tracking.
    for factor in [0_u8, 1, 2, 3] {
        values.oversample = factor;
        values.stereo_mode = factor % 3;
        values.safety_clip = factor % 2 == 1;
        processor.prepare_block(&values);
        for i in 0..256 {
            let x = (i as f32 * 0.03).sin() * 0.25;
            let _ = processor.process_stereo_sample(x, x * 0.6, &values);
            let _ = processor.process_mono_sample(x, &values);
        }
    }

    ALLOCS.with(|count| count.set(0));
    TRACKING.with(|tracking| tracking.set(true));

    for step in 0..4096usize {
        if step % 32 == 0 {
            let phase = step / 32;
            values.oversample = (phase % 4) as u8; // 0, 1, 2 and invalid 3
            values.stereo_mode = ((phase / 4) % 4) as u8;
            values.stereo_link = match (phase / 8) % 5 {
                0 => 0.0,
                1 => 0.25,
                2 => 0.5,
                3 => 0.75,
                _ => 1.0,
            };
            values.web_mode = (phase / 3) % 2 == 0;
            values.delta = (phase / 5) % 2 == 0;
            values.safety_clip = (phase / 7) % 2 == 0;
            values.low_freq = if (phase / 2) % 2 == 0 { 120.0 } else { 300.0 };
            values.high_freq = if (phase / 6) % 2 == 0 {
                2_500.0
            } else {
                8_000.0
            };
            processor.prepare_block(&values);
        }
        let x = (step as f32 * 0.013).sin() * 0.2;
        if step % 5 == 0 {
            let _ = processor.process_mono_sample(x, &values);
        } else {
            let _ = processor.process_stereo_sample(x, x * 0.4, &values);
        }
    }

    TRACKING.with(|tracking| tracking.set(false));
    let allocations = ALLOCS.with(Cell::get);
    assert_eq!(
        allocations, 0,
        "oversample factor switch allocated {allocations} time(s)"
    );
}

#[test]
fn stereo_mode_and_link_sweep_is_allocation_free() {
    let mut processor = SpectralProcessor::new(48_000.0);
    let mut values = base_values();
    values.bands[0].attack = 9.0;
    values.bands[1].attack = -6.0;
    values.bands[2].sustain = 6.0;
    values.web_mode = true;

    // Warm every mode and several link positions before tracking.
    for mode in [0_u8, 1, 2] {
        values.stereo_mode = mode;
        values.stereo_link = 0.5;
        processor.prepare_block(&values);
        for i in 0..256 {
            let x = (i as f32 * 0.03).sin() * 0.25;
            let _ = processor.process_stereo_sample(x, x * 0.6, &values);
        }
    }

    ALLOCS.with(|count| count.set(0));
    TRACKING.with(|tracking| tracking.set(true));

    for step in 0..4096usize {
        if step % 16 == 0 {
            values.stereo_mode = (step / 16) as u8 % 4; // includes invalid fallback 3
            values.stereo_link = match (step / 16) % 5 {
                0 => 0.0,
                1 => 0.25,
                2 => 0.5,
                3 => 0.75,
                _ => 1.0,
            };
            values.low_freq = if step % 64 == 0 { 120.0 } else { 200.0 };
            values.env_curve = if step % 32 == 0 { 0.5 } else { 0.0 };
            processor.prepare_block(&values);
        }
        let x = (step as f32 * 0.013).sin() * 0.2;
        if step % 5 == 0 {
            let _ = processor.process_mono_sample(x, &values);
        } else {
            let _ = processor.process_stereo_sample(x, x * 0.4, &values);
        }
    }

    TRACKING.with(|tracking| tracking.set(false));
    let allocations = ALLOCS.with(Cell::get);
    assert_eq!(
        allocations, 0,
        "stereo mode/link sweep allocated {allocations} time(s)"
    );
}

#[test]
fn plugin_process_is_allocation_free() {
    // No warm-up: everything from the first `process()` call after `activate` is counted.
    let mut plugin = HostedPlugin::new(48_000.0, 2);
    plugin.set("web_mode", 1.0);
    plugin.set("low_attack", 9.0);
    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 64];

    ALLOCS.with(|count| count.set(0));
    for block in 0..256usize {
        // Changes happen between calls, outside the counted window.
        if block % 16 == 0 {
            let phase = (block / 16) as f32;
            plugin.set("oversample", phase % 3.0);
            plugin.set("stereo_mode", phase % 3.0);
            plugin.set("web_mode", phase % 2.0);
            plugin.set("safety_clip", (phase / 2.0).floor() % 2.0);
            plugin.set("mid_solo", (phase / 4.0).floor() % 2.0);
            plugin.set("low_freq", 120.0 + 20.0 * phase);
        }
        for i in 0..64 {
            left[i] = ((block * 64 + i) as f32 * 0.03).sin() * 0.4;
            right[i] = left[i] * 0.6;
        }
        plugin.process_bracketed(
            &mut [&mut left[..], &mut right[..]],
            || TRACKING.with(|tracking| tracking.set(true)),
            || TRACKING.with(|tracking| tracking.set(false)),
        );
    }

    let allocations = ALLOCS.with(Cell::get);
    assert_eq!(
        allocations, 0,
        "SpectralOrgasm::process() allocated {allocations} time(s)"
    );
}
