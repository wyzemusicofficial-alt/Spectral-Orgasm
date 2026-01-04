use criterion::{criterion_group, criterion_main, Criterion};
use spectral_orgasm::dsp::crossover::ThreeBandCrossover;
use spectral_orgasm::dsp::transientshaper::TransientProcessor;
use std::hint::black_box;

fn benchmark_transient_shaper(c: &mut Criterion) {
    let mut shaper = TransientProcessor::new(44100.0);
    shaper.set_times(5.0, 50.0);

    c.bench_function("transient_shaper_process_sample", |b| {
        b.iter(|| {
            let input = black_box(0.5);
            black_box(shaper.process(input, 6.0, -3.0))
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

fn benchmark_full_chain(c: &mut Criterion) {
    let mut crossover = ThreeBandCrossover::new(44100.0, 200.0, 4000.0);
    let mut shaper_low = TransientProcessor::new(44100.0);
    let mut shaper_mid = TransientProcessor::new(44100.0);
    let mut shaper_high = TransientProcessor::new(44100.0);

    shaper_low.set_times(5.0, 50.0);
    shaper_mid.set_times(5.0, 50.0);
    shaper_high.set_times(5.0, 50.0);

    c.bench_function("full_processing_chain", |b| {
        b.iter(|| {
            let input = black_box(0.5);
            let (low, mid, high) = crossover.process(input);
            let low_shaped = shaper_low.process(low, 6.0, 0.0);
            let mid_shaped = shaper_mid.process(mid, 3.0, 0.0);
            let high_shaped = shaper_high.process(high, 9.0, 0.0);
            black_box(low_shaped + mid_shaped + high_shaped)
        })
    });
}

criterion_group!(
    benches,
    benchmark_transient_shaper,
    benchmark_crossover,
    benchmark_full_chain
);
criterion_main!(benches);
