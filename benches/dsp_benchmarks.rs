use criterion::{criterion_group, criterion_main, Criterion};
use spectral_orgasm::dsp::chain::{
    BandValues, ClipParams, CombParams, ProcessingValues, SpectralProcessor,
};
use spectral_orgasm::dsp::combfilter::CombFilter;
use spectral_orgasm::dsp::crossover::ThreeBandCrossover;
use spectral_orgasm::dsp::transientshaper::TransientProcessor;
use std::hint::black_box;

// NOTE ON `black_box` USAGE (2026-11-10):
// The dB arguments used to be plain literals, which let the optimizer constant-fold
// `db_to_gain`'s `powf` for the whole benchmark — the per-sample conversion was never
// measured. All dB values now pass through `black_box` so they stay opaque and the
// conversion path is exercised. See knowledge/06 - Testing and Quality/Benchmarks.md.

fn benchmark_transient_shaper(c: &mut Criterion) {
    // Envelope times match the legacy defaults used by `ChannelProcessor`.
    let mut shaper = TransientProcessor::new(44100.0, 5.0, 50.0, 20.0, 200.0);
    shaper.set_times(5.0, 50.0);

    c.bench_function("transient_shaper_process_sample", |b| {
        b.iter(|| {
            let input = black_box(0.5);
            let attack_db = black_box(6.0_f32);
            let sustain_db = black_box(-3.0_f32);
            black_box(shaper.process(input, attack_db, sustain_db))
        })
    });

    // Same workload with the linear-slew envelope shape (ADR-0014).
    let mut shaper_curve = TransientProcessor::new(44100.0, 5.0, 50.0, 20.0, 200.0);
    shaper_curve.set_times(5.0, 50.0);
    shaper_curve.set_curve(1.0);
    c.bench_function("transient_shaper_process_sample_curve1", |b| {
        b.iter(|| {
            let input = black_box(0.5);
            let attack_db = black_box(6.0_f32);
            let sustain_db = black_box(-3.0_f32);
            black_box(shaper_curve.process(input, attack_db, sustain_db))
        })
    });
}

/// Worst case for the gain cache: the dB values change on every call, so the cached
/// Attack/Sustain linear gains are recomputed (two `powf`) every sample. Production only
/// sees this when a parameter is being automated (and even then, per block).
fn benchmark_transient_shaper_param_change(c: &mut Criterion) {
    let mut shaper = TransientProcessor::new(44100.0, 5.0, 50.0, 20.0, 200.0);
    shaper.set_times(5.0, 50.0);

    let mut flip = 0u32;
    c.bench_function("transient_shaper_process_sample_param_change", |b| {
        b.iter(|| {
            flip = flip.wrapping_add(1);
            let input = black_box(0.5);
            let (attack_db, sustain_db) = if flip & 1 == 0 {
                (black_box(6.0_f32), black_box(-3.0_f32))
            } else {
                (black_box(3.0_f32), black_box(-1.5_f32))
            };
            black_box(shaper.process(input, attack_db, sustain_db))
        })
    });
}

fn benchmark_crossover(c: &mut Criterion) {
    let mut crossover = ThreeBandCrossover::new(44100.0, 200.0, 4000.0);

    c.bench_function("crossover_process_sample", |b| {
        b.iter(|| {
            let input = black_box(0.5);
            black_box(crossover.process(input))
        })
    });
}

fn benchmark_comb(c: &mut Criterion) {
    let mut comb = CombFilter::new(44100.0);
    comb.set_delay_ms(5.0);
    comb.set_feedback(0.5);
    comb.set_mix(1.0);

    c.bench_function("comb_filter_process_sample", |b| {
        b.iter(|| {
            let input = black_box(0.5);
            black_box(comb.process(input))
        })
    });
}

fn benchmark_full_chain(c: &mut Criterion) {
    let mut crossover = ThreeBandCrossover::new(44100.0, 200.0, 4000.0);
    let mut shaper_low = TransientProcessor::new(44100.0, 5.0, 50.0, 20.0, 200.0);
    let mut shaper_mid = TransientProcessor::new(44100.0, 5.0, 50.0, 20.0, 200.0);
    let mut shaper_high = TransientProcessor::new(44100.0, 5.0, 50.0, 20.0, 200.0);

    shaper_low.set_times(5.0, 50.0);
    shaper_mid.set_times(5.0, 50.0);
    shaper_high.set_times(5.0, 50.0);

    c.bench_function("full_processing_chain", |b| {
        b.iter(|| {
            let input = black_box(0.5);
            let (low, mid, high) = crossover.process(input);
            let low_shaped = shaper_low.process(low, black_box(6.0_f32), black_box(0.0_f32));
            let mid_shaped = shaper_mid.process(mid, black_box(3.0_f32), black_box(0.0_f32));
            let high_shaped = shaper_high.process(high, black_box(9.0_f32), black_box(0.0_f32));
            black_box(low_shaped + mid_shaped + high_shaped)
        })
    });
}

/// Realistic values for `SpectralProcessor` (stereo path). Mirrors the plugin defaults:
/// crossover 200/4000 Hz, base envelope times 5/50 ms with 1x fast / 4x slow multipliers,
/// Attack 6/3/9 dB on low/mid/high, unity band gain, 100 % wet.
fn bench_values(web_mode: bool) -> ProcessingValues {
    let band = |attack: f32, delay_ms: f32| BandValues {
        attack,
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
        bands: [band(6.0, 5.0), band(3.0, 3.0), band(9.0, 1.5)],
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
        web_mode,
        delta: false,
        safety_clip: false,
        dc_blocker: true,
        clip: ClipParams::default(),
        solo: [false; 3],
        bypass: [false; 3],
    }
}

/// Full per-sample path through `SpectralProcessor` (both channels): DC blocker,
/// crossover, three shapers, optional combs, mix/delta, output gain, clamps.
/// Excludes per-block work (`prepare_block`, param snapshot) and the rtrb push.
fn benchmark_full_process(c: &mut Criterion) {
    for (name, web_mode) in [
        ("full_process_stereo_sample", false),
        ("full_process_stereo_sample_web", true),
    ] {
        let mut processor = SpectralProcessor::new(44100.0);
        let vals = bench_values(web_mode);
        processor.prepare_block(&vals);

        c.bench_function(name, |b| {
            b.iter(|| {
                let out = processor.process_stereo_sample(
                    black_box(0.5),
                    black_box(0.5),
                    black_box(&vals),
                );
                black_box(out)
            })
        });
    }
}

/// Corrected paths exercised by the Phase 0 fixes (D1-D6): Mix/Delta reference
/// (D4), true-mute gains (D6), active per-sample gain ramps (D6), and Web fade
/// toggling including the one-time comb buffer clear (D2). The measured path is
/// the full per-sample `SpectralProcessor` stereo chain as in `benchmark_full_process`.
fn benchmark_corrected_paths(c: &mut Criterion) {
    let variants: [(&str, ProcessingValues); 9] = [
        ("full_process_stereo_sample_mix50", {
            let mut vals = bench_values(false);
            vals.mix = 0.5;
            vals
        }),
        ("full_process_stereo_sample_delta", {
            let mut vals = bench_values(false);
            vals.delta = true;
            vals
        }),
        ("full_process_stereo_sample_gain_muted", {
            let mut vals = bench_values(false);
            vals.input_gain = 0.0;
            vals.output_gain = 0.0;
            vals
        }),
        ("full_process_stereo_sample_mix0", {
            let mut vals = bench_values(false);
            vals.mix = 0.0;
            vals
        }),
        ("full_process_stereo_sample_soft_clip", {
            let mut vals = bench_values(false);
            vals.safety_clip = true;
            vals.clip = ClipParams::from_db(true, -18.0, 6.0, -3.0);
            vals
        }),
        ("full_process_stereo_sample_linked_100", {
            let mut vals = bench_values(false);
            vals.stereo_mode = 1;
            vals.stereo_link = 1.0;
            vals
        }),
        ("full_process_stereo_sample_mid_side", {
            let mut vals = bench_values(false);
            vals.stereo_mode = 2;
            vals
        }),
        ("full_process_stereo_sample_oversample_2x", {
            let mut vals = bench_values(false);
            vals.oversample = 1;
            vals
        }),
        ("full_process_stereo_sample_oversample_4x", {
            let mut vals = bench_values(false);
            vals.oversample = 2;
            vals
        }),
    ];

    for (name, vals) in variants {
        let mut processor = SpectralProcessor::new(44_100.0);
        processor.prepare_block(&vals);
        c.bench_function(name, |b| {
            b.iter(|| {
                let out = processor.process_stereo_sample(
                    black_box(0.5),
                    black_box(0.5),
                    black_box(&vals),
                );
                black_box(out)
            })
        });
    }

    // Active 10 ms gain ramps (ceil(0.010 * 44100) = 441 samples). The target reverses
    // every ramp length, so the per-sample ramp step is traversed nearly continuously.
    // `prepare_block` is called once per 441 samples (amortized, includes re-arm work).
    {
        let mut processor = SpectralProcessor::new(44_100.0);
        let mut vals = bench_values(false);
        processor.prepare_block(&vals);
        let mut n = 0u32;
        c.bench_function("full_process_stereo_sample_gain_ramp", |b| {
            b.iter(|| {
                if n.is_multiple_of(441) {
                    let high = (n / 441).is_multiple_of(2);
                    vals.input_gain = if high { 1.0 } else { 0.5 };
                    vals.output_gain = if high { 1.0 } else { 0.5 };
                    processor.prepare_block(&vals);
                }
                n = n.wrapping_add(1);
                let out = processor.process_stereo_sample(
                    black_box(0.5),
                    black_box(0.5),
                    black_box(&vals),
                );
                black_box(out)
            })
        });
    }

    // Web toggle fade and comb clear (D2): each iteration processes a 512-frame
    // block and toggles Web at the block edge, exercising the 10 ms fade in both
    // directions and the buffer clear once each off-fade settles. Reports time per
    // 512-frame block (divide by 512 for the per-sample equivalent).
    {
        let mut processor = SpectralProcessor::new(44_100.0);
        let mut vals = bench_values(true);
        let mut block_idx = 0u32;
        c.bench_function("full_process_stereo_block512_web_toggle", |b| {
            b.iter(|| {
                vals.web_mode = block_idx.is_multiple_of(2);
                block_idx = block_idx.wrapping_add(1);
                processor.prepare_block(&vals);
                let mut acc = 0.0_f32;
                for _ in 0..512 {
                    let x = black_box(0.5_f32);
                    let (l, _) = processor.process_stereo_sample(x, x, black_box(&vals));
                    acc += l * 0.001_953_125;
                }
                black_box(acc)
            })
        });
    }
}

criterion_group!(
    benches,
    benchmark_transient_shaper,
    benchmark_transient_shaper_param_change,
    benchmark_crossover,
    benchmark_comb,
    benchmark_full_chain,
    benchmark_full_process,
    benchmark_corrected_paths
);
criterion_main!(benches);
