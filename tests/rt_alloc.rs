//! Real-time allocation guard for the DSP chain.
//!
//! The test installs a global allocator that counts allocations made on the test thread.
//! It warms up the processor, then runs many blocks of `prepare_block` + per-sample
//! processing while mutating parameters and toggling modes. Any allocation on the test
//! thread during that window is a failure.
//!
//! Coverage limit: this exercises `SpectralProcessor` directly. It does not construct a
//! host `Buffer` or `ProcessContext`, so it does not cover the wrapper code in
//! `SpectralOrgasm::process()` (sample iteration, buffer mutation, rtrb push). Those are
//! documented in `MANUAL_TESTS.md` / the final report.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use spectral_orgasm::dsp::chain::{CombParams, ProcessingValues, SpectralProcessor};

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
                values.low_attack = 6.0;
                values.mid_sustain = -6.0;
                values.high_attack = 3.0;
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
                values.bypass = [false; 3];
            }
            3 => {
                values.safety_clip = false;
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
                values.web_low.delay_ms = 1.25;
                values.web_mid.delay_ms = 12.0;
                values.web_high.delay_ms = 49.0;
            }
            6 => {
                values.web_low.feedback = -0.9;
                values.web_mid.feedback = 0.9;
                values.web_high.feedback = 0.0;
                values.web_low.mix = 0.0;
                values.web_mid.mix = 1.0;
            }
            7 => {
                values.web_mode = false;
                values.delta = false;
                values.mix = 0.5;
                values.output_gain = 0.5;
                values.input_gain = 2.0;
            }
            _ => unreachable!(),
        }

        processor.prepare_block(&values);

        for i in 0..64 {
            let sample = (i as f32 * 0.1).sin() * 0.3;
            if block % 2 == 0 {
                let _ = processor.process_stereo_sample(sample, sample * 0.8, &values);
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
