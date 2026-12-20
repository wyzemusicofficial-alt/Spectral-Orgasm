//! DSP acceptance tests - T1/T2 (D4/D5): wet flatness, phase-matched Mix/Delta,
//! and the explicit release `full_sweep`.

use std::f64::consts::PI;

use spectral_orgasm::dsp::biquad::BiquadCoeffs;
use spectral_orgasm::dsp::chain::ProcessingValues;

mod common;
use common::{base_values, max_abs, render_mono_at, sine, sine_at, SR};

fn level_db_at(values: &ProcessingValues, freq: f64, sample_rate: f64) -> f64 {
    const DISCARD: usize = 48_000;
    const MEASURE: usize = 48_000;
    let input = sine_at(DISCARD + MEASURE, freq, 0.1, sample_rate);
    let output = render_mono_at(values, &input, sample_rate as f32);
    let mut y2 = 0.0_f64;
    let mut x2 = 0.0_f64;
    for i in DISCARD..DISCARD + MEASURE {
        let y = output[i] as f64;
        let x = input[i] as f64;
        y2 += y * y;
        x2 += x * x;
    }
    10.0 * (y2 / x2).log10()
}

// ---------------------------------------------------------------------------
// T1 (D5): wet flatness through real renders (SOUND A)
// ---------------------------------------------------------------------------

fn split_values(low_freq: f32, high_freq: f32) -> ProcessingValues {
    let mut values = base_values();
    values.low_freq = low_freq;
    values.high_freq = high_freq;
    values
}

fn measure_flat(values: &ProcessingValues, tone: f64, sample_rate: f64, label: &str) -> f64 {
    let db = level_db_at(values, tone, sample_rate);
    eprintln!(
        "T1 {label} sr={sample_rate} low={} high={} tone={tone} -> {db:+.5} dB",
        values.low_freq, values.high_freq
    );
    db
}

#[test]
fn t1_wet_flatness_close_splits_and_corners() {
    // Baseline before D5: 500/1000 at 500/610/1000 Hz = -2.75491/-3.55960/-1.08260 dB.
    let cases: &[(f32, f32, &[f64])] = &[
        (500.0, 1000.0, &[500.0, 610.0, 1000.0]),
        (200.0, 4000.0, &[195.0, 200.0, 1000.0, 4000.0, 4182.0]),
        (20.0, 1000.0, &[20.0, 500.0, 1000.0]),
        (21.0, 1000.0, &[21.0, 500.0, 1000.0]),
        (22.0, 4000.0, &[22.0, 1000.0, 4000.0]),
        (41.0, 15960.0, &[41.0, 1000.0, 15960.0]),
        (20.0, 16000.0, &[20.0, 1000.0, 16000.0]),
        (200.0, 1000.0, &[200.0, 1000.0]),
        (500.0, 4000.0, &[500.0, 4000.0]),
        (200.0, 15960.0, &[200.0, 15960.0]),
        (500.0, 16000.0, &[500.0, 16000.0]),
    ];

    let mut failures = Vec::new();
    for &(low, high, tones) in cases {
        let values = split_values(low, high);
        for &tone in tones {
            let db = measure_flat(&values, tone, 48_000.0, "fast");
            if db.abs() > 0.10 {
                failures.push(format!("low={low} high={high} tone={tone}: {db:+.5} dB"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "flatness target exceeded (|error| <= 0.10 dB):\n{}",
        failures.join("\n")
    );
}

#[test]
fn t1_wet_flatness_other_sample_rates() {
    let mut failures = Vec::new();
    for &(sr, low, high, tones) in &[
        (
            44_100.0_f64,
            500.0_f32,
            1000.0_f32,
            &[500.0, 610.0, 1000.0][..],
        ),
        (44_100.0, 200.0, 4000.0, &[200.0, 4000.0]),
        (96_000.0, 500.0, 1000.0, &[500.0, 610.0, 1000.0]),
        (96_000.0, 200.0, 4000.0, &[200.0, 4000.0]),
    ] {
        let values = split_values(low, high);
        for &tone in tones {
            let db = measure_flat(&values, tone, sr, "rate");
            if db.abs() > 0.10 {
                failures.push(format!(
                    "sr={sr} low={low} high={high} tone={tone}: {db:+.5} dB"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "flatness target exceeded at other sample rates:\n{}",
        failures.join("\n")
    );
}

// ---------------------------------------------------------------------------
// T2 (D4): phase-matched Mix and Delta
// ---------------------------------------------------------------------------

const T2_TONES: [f64; 18] = [
    50.0, 100.0, 150.0, 175.0, 195.0, 200.0, 225.0, 250.0, 400.0, 1000.0, 2000.0, 3500.0, 4000.0,
    4182.0, 4250.0, 4500.0, 8000.0, 16000.0,
];

fn residual_peak(values: &ProcessingValues, input: &[f32]) -> f32 {
    max_abs(&render_mono_at(values, input, SR))
}

#[test]
fn t2_neutral_mix_matches_wet_and_is_flat() {
    let wet_values = base_values();
    let mut mix50 = base_values();
    mix50.mix = 0.5;

    let mut failures = Vec::new();
    for &tone in &T2_TONES {
        let wet = level_db_at(&wet_values, tone, 48_000.0);
        let half = level_db_at(&mix50, tone, 48_000.0);
        eprintln!("T2 tone {tone}: wet {wet:+.5} dB, mix50 {half:+.5} dB");
        if (half - wet).abs() > 0.001 {
            failures.push(format!("tone {tone}: mix50 {half:+.5} vs wet {wet:+.5} dB"));
        }
        if half.abs() > 0.10 {
            failures.push(format!("tone {tone}: mix50 {half:+.5} dB is not flat"));
        }
    }
    assert!(
        failures.is_empty(),
        "Mix 50% is not phase-matched to the neutral wet path:\n{}",
        failures.join("\n")
    );

    // Mix 0% is the crossover all-pass of the input: flat magnitude, shifted phase
    // (not a bit-exact bypass). Mix 100% is the wet path.
    let mut mix0 = base_values();
    mix0.mix = 0.0;
    let mut mix100 = base_values();
    mix100.mix = 1.0;
    for &tone in &[50.0, 195.0, 200.0, 1000.0, 4000.0, 4182.0, 16000.0] {
        let db0 = level_db_at(&mix0, tone, 48_000.0);
        let db100 = level_db_at(&mix100, tone, 48_000.0);
        assert!(
            db0.abs() <= 0.10,
            "Mix 0% tone {tone}: {db0:+.5} dB not flat"
        );
        assert!(
            db100.abs() <= 0.10,
            "Mix 100% tone {tone}: {db100:+.5} dB not flat"
        );
    }
    let input = sine(4_096, 200.0, 0.1);
    let out = render_mono_at(&mix0, &input, SR);
    let shifted = input
        .iter()
        .zip(&out)
        .map(|(&x, &y)| (x - y).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        shifted > 1e-3,
        "Mix 0% looked like a bit-exact bypass instead of the crossover all-pass (max diff {shifted})"
    );
}

#[test]
fn t2_neutral_delta_is_silent_but_shaping_leaves_residual() {
    let mut delta = base_values();
    delta.delta = true;

    // Tones across the range.
    for &tone in &T2_TONES {
        let input = sine_at(96_000, tone, 0.1, 48_000.0);
        let peak = residual_peak(&delta, &input);
        assert!(
            peak <= 1e-6,
            "neutral Delta residual {peak} at tone {tone} Hz"
        );
    }

    // Low-level impulses.
    let mut impulses = vec![0.0_f32; 24_000];
    for i in (0..impulses.len()).step_by(997) {
        impulses[i] = if i % 2 == 0 { 1e-3 } else { -5e-4 };
    }
    let peak = residual_peak(&delta, &impulses);
    assert!(peak <= 1e-6, "neutral Delta residual {peak} on impulses");

    // Deterministic noise (LCG).
    let mut seed = 0x1234_5678_u32;
    let noise: Vec<f32> = (0..24_000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / 16_777_215.0 - 0.5) * 0.2
        })
        .collect();
    let peak = residual_peak(&delta, &noise);
    assert!(peak <= 1e-6, "neutral Delta residual {peak} on noise");

    // A non-neutral control must leave a real residual.
    let mut boosted = delta;
    boosted.bands[0].attack = 6.0;
    boosted.bands[1].attack = 6.0;
    boosted.bands[2].attack = 6.0;
    let boosted_peak = residual_peak(&boosted, &impulses);
    assert!(
        boosted_peak > 1e-4,
        "Delta with +6 dB Attack boost stayed silent ({boosted_peak})"
    );
    eprintln!("T2 neutral delta <= 1e-6; +6 dB attack residual peak {boosted_peak}");
}

// ---------------------------------------------------------------------------
// Explicit release sweep (T1/T2 wide coverage)
// ---------------------------------------------------------------------------

#[inline]
fn c_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

#[inline]
fn c_add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

/// Evaluate a biquad's transfer function at e^{jw} using its stored f32 coefficients
/// promoted to f64, with precomputed sin(w)/cos(w).
#[inline]
fn biquad_eval_sc(coeffs: BiquadCoeffs, sin1: f64, cos1: f64) -> (f64, f64) {
    let b0 = f64::from(coeffs.b0);
    let b1 = f64::from(coeffs.b1);
    let b2 = f64::from(coeffs.b2);
    let a1 = f64::from(coeffs.a1);
    let a2 = f64::from(coeffs.a2);
    let sin2 = 2.0 * sin1 * cos1;
    let cos2 = 2.0 * cos1 * cos1 - 1.0;
    let num_re = b0 + b1 * cos1 + b2 * cos2;
    let num_im = -(b1 * sin1 + b2 * sin2);
    let den_re = 1.0 + a1 * cos1 + a2 * cos2;
    let den_im = -(a1 * sin1 + a2 * sin2);
    let den2 = den_re * den_re + den_im * den_im;
    (
        (num_re * den_re + num_im * den_im) / den2,
        (num_im * den_re - num_re * den_im) / den2,
    )
}

#[derive(Clone, Copy, Debug)]
struct SweepExtreme {
    db: f64,
    low: f32,
    high: f32,
    tone: f64,
}

struct GridSweep {
    max: SweepExtreme,
    min: SweepExtreme,
}

/// Analytic three-band sum over every legal low/high split pair at the supplied
/// tones:
/// sum = AP_high * LP2_low + HP2_low * (LP2_high + HP2_high)
/// using the repository's f32 coefficients evaluated in f64.
fn sweep_split_grid(sr: f32, tones: &[f64]) -> GridSweep {
    let q = std::f32::consts::FRAC_1_SQRT_2;
    let low_count = 481usize; // 20..=500 step 1
    let high_count = 1501usize; // 1000..=16000 step 10
    let n = tones.len();

    let trig: Vec<(f64, f64)> = tones
        .iter()
        .map(|&t| {
            let omega = 2.0 * PI * t / f64::from(sr);
            omega.sin_cos()
        })
        .collect();

    let mut low_lp2 = vec![(0.0_f64, 0.0_f64); low_count * n];
    let mut low_hp2 = vec![(0.0_f64, 0.0_f64); low_count * n];
    for li in 0..low_count {
        let freq = 20.0 + li as f32;
        let lp = BiquadCoeffs::lowpass(sr, freq, q);
        let hp = BiquadCoeffs::highpass(sr, freq, q);
        for (k, &(s, c)) in trig.iter().enumerate() {
            let l1 = biquad_eval_sc(lp, s, c);
            let l2 = c_mul(l1, l1);
            let h1 = biquad_eval_sc(hp, s, c);
            let h2 = c_mul(h1, h1);
            low_lp2[li * n + k] = l2;
            low_hp2[li * n + k] = h2;
        }
    }

    let mut hi_ap = vec![(0.0_f64, 0.0_f64); high_count * n];
    let mut hi_sum = vec![(0.0_f64, 0.0_f64); high_count * n];
    for hi in 0..high_count {
        let freq = 1000.0 + hi as f32 * 10.0;
        let lp = BiquadCoeffs::lowpass(sr, freq, q);
        let hp = BiquadCoeffs::highpass(sr, freq, q);
        let ap = BiquadCoeffs::allpass(sr, freq, q);
        for (k, &(s, c)) in trig.iter().enumerate() {
            let lp1 = biquad_eval_sc(lp, s, c);
            let hp1 = biquad_eval_sc(hp, s, c);
            let lp2 = c_mul(lp1, lp1);
            let hp2 = c_mul(hp1, hp1);
            hi_ap[hi * n + k] = biquad_eval_sc(ap, s, c);
            hi_sum[hi * n + k] = c_add(lp2, hp2);
        }
    }

    let mut max_ext = SweepExtreme {
        db: f64::NEG_INFINITY,
        low: 0.0,
        high: 0.0,
        tone: 0.0,
    };
    let mut min_ext = SweepExtreme {
        db: f64::INFINITY,
        low: 0.0,
        high: 0.0,
        tone: 0.0,
    };
    let mut max_mag = 0.0_f64;
    let mut min_mag = f64::INFINITY;

    for li in 0..low_count {
        let low = 20.0 + li as f32;
        for hi in 0..high_count {
            let high = 1000.0 + hi as f32 * 10.0;
            for k in 0..n {
                let low_term = c_mul(hi_ap[hi * n + k], low_lp2[li * n + k]);
                let high_term = c_mul(low_hp2[li * n + k], hi_sum[hi * n + k]);
                let z = c_add(low_term, high_term);
                let mag = z.0.hypot(z.1);
                if mag > max_mag {
                    max_mag = mag;
                    max_ext = SweepExtreme {
                        db: 20.0 * mag.log10(),
                        low,
                        high,
                        tone: tones[k],
                    };
                }
                if mag < min_mag {
                    min_mag = mag;
                    min_ext = SweepExtreme {
                        db: 20.0 * mag.log10(),
                        low,
                        high,
                        tone: tones[k],
                    };
                }
            }
        }
    }

    GridSweep {
        max: max_ext,
        min: min_ext,
    }
}

/// Full 1 Hz tone sweep (20..=20000) for representative low splits across every
/// legal high split. Returns the most positive and most negative magnitude errors.
fn sweep_full_tones_48k(selected_lows: &[f32]) -> GridSweep {
    let sr = 48_000.0_f32;
    let q = std::f32::consts::FRAC_1_SQRT_2;
    let tones: Vec<f64> = (20..=20_000).map(f64::from).collect();
    let n = tones.len();
    let trig: Vec<(f64, f64)> = tones
        .iter()
        .map(|&t| {
            let omega = 2.0 * PI * t / f64::from(sr);
            omega.sin_cos()
        })
        .collect();

    let mut low_lp2 = vec![(0.0_f64, 0.0_f64); selected_lows.len() * n];
    let mut low_hp2 = vec![(0.0_f64, 0.0_f64); selected_lows.len() * n];
    for (si, &low) in selected_lows.iter().enumerate() {
        let lp = BiquadCoeffs::lowpass(sr, low, q);
        let hp = BiquadCoeffs::highpass(sr, low, q);
        for (k, &(s, c)) in trig.iter().enumerate() {
            let lp1 = biquad_eval_sc(lp, s, c);
            let hp1 = biquad_eval_sc(hp, s, c);
            low_lp2[si * n + k] = c_mul(lp1, lp1);
            low_hp2[si * n + k] = c_mul(hp1, hp1);
        }
    }

    let mut max_ext = SweepExtreme {
        db: f64::NEG_INFINITY,
        low: 0.0,
        high: 0.0,
        tone: 0.0,
    };
    let mut min_ext = SweepExtreme {
        db: f64::INFINITY,
        low: 0.0,
        high: 0.0,
        tone: 0.0,
    };
    let mut max_mag = 0.0_f64;
    let mut min_mag = f64::INFINITY;

    for hi in 0..1501usize {
        let high = 1000.0 + hi as f32 * 10.0;
        let lp = BiquadCoeffs::lowpass(sr, high, q);
        let hp = BiquadCoeffs::highpass(sr, high, q);
        let ap = BiquadCoeffs::allpass(sr, high, q);
        for (k, &(s, c)) in trig.iter().enumerate() {
            let lp1 = biquad_eval_sc(lp, s, c);
            let hp1 = biquad_eval_sc(hp, s, c);
            let hi_sum = c_add(c_mul(lp1, lp1), c_mul(hp1, hp1));
            let hi_ap = biquad_eval_sc(ap, s, c);
            for (si, &low) in selected_lows.iter().enumerate() {
                let z = c_add(
                    c_mul(hi_ap, low_lp2[si * n + k]),
                    c_mul(low_hp2[si * n + k], hi_sum),
                );
                let mag = z.0.hypot(z.1);
                if mag > max_mag {
                    max_mag = mag;
                    max_ext = SweepExtreme {
                        db: 20.0 * mag.log10(),
                        low,
                        high,
                        tone: tones[k],
                    };
                }
                if mag < min_mag {
                    min_mag = mag;
                    min_ext = SweepExtreme {
                        db: 20.0 * mag.log10(),
                        low,
                        high,
                        tone: tones[k],
                    };
                }
            }
        }
    }

    GridSweep {
        max: max_ext,
        min: min_ext,
    }
}

fn check_real_flat(sr: f32, low: f32, high: f32, tone: f64, tag: &str, limit: f64) -> f64 {
    let values = split_values(low, high);
    let db = level_db_at(&values, tone, f64::from(sr));
    assert!(
        db.abs() <= limit,
        "full_sweep real render {tag} sr={sr} low={low} high={high} tone={tone}: {db:+.5} dB exceeds {limit} dB"
    );
    db
}

#[test]
#[ignore = "expensive release sweep; run with --release --ignored"]
fn full_sweep() {
    let grid_tones = [
        20.0, 21.0, 22.0, 30.0, 40.0, 41.0, 50.0, 100.0, 150.0, 200.0, 250.0, 300.0, 400.0, 500.0,
        610.0, 700.0, 1000.0, 1200.0, 1500.0, 2000.0, 2500.0, 3000.0, 3500.0, 4000.0, 4182.0,
        5000.0, 6000.0, 8000.0, 10000.0, 12000.0, 14000.0, 15960.0, 16000.0, 18000.0, 20000.0,
    ];

    let mut worst_real_db = 0.0_f64;

    for sr in [48_000.0_f32, 44_100.0, 96_000.0] {
        let grid = sweep_split_grid(sr, &grid_tones);
        let worst = if grid.max.db.abs() >= grid.min.db.abs() {
            grid.max
        } else {
            grid.min
        };
        eprintln!(
            "full_sweep grid sr={sr}: max {:+.5} dB at low={} high={} tone={}; min {:+.5} dB at low={} high={} tone={}; worst_abs={:.5}",
            grid.max.db,
            grid.max.low,
            grid.max.high,
            grid.max.tone,
            grid.min.db,
            grid.min.low,
            grid.min.high,
            grid.min.tone,
            worst.db.abs()
        );
        // T1's <=0.10 dB target is at 48 kHz (and 44.1 kHz passes it too). At 96 kHz
        // the f32 coefficient quantization of the low LR4 split itself (low <= 41 Hz,
        // ~20 Hz tones: LP2+HP2 magnitude ~-0.37 dB) dominates; log it separately with
        // a bound just above that known f32 corner rather than masking it.
        let limit = if (sr - 96_000.0).abs() < 1.0 {
            0.40
        } else {
            0.10
        };
        assert!(
            grid.max.db.abs() <= limit && grid.min.db.abs() <= limit,
            "full_sweep model sr={sr} exceeded {limit} dB (max {:+.5}, min {:+.5})",
            grid.max.db,
            grid.min.db
        );

        // Cross-check the analytic extrema with real renders through the processor.
        let db_max = check_real_flat(
            sr,
            grid.max.low,
            grid.max.high,
            grid.max.tone,
            "grid max",
            limit,
        );
        let db_min = check_real_flat(
            sr,
            grid.min.low,
            grid.min.high,
            grid.min.tone,
            "grid min",
            limit,
        );
        eprintln!(
            "full_sweep real extrema sr={sr}: max {:+.5} dB, min {:+.5} dB (bound {limit} dB)",
            db_max, db_min
        );
        worst_real_db = worst_real_db.max(db_max.abs()).max(db_min.abs());
    }

    // Full 1 Hz tone sweep at 48 kHz over representative low splits (extremes and
    // corners) across every high split.
    let full_tones = sweep_full_tones_48k(&[20.0, 21.0, 22.0, 41.0, 200.0, 500.0]);
    eprintln!(
        "full_sweep 1Hz tones 48k lows=[20,21,22,41,200,500] highs=1000..16000/10: max {:+.5} dB at low={} high={} tone={}; min {:+.5} dB at low={} high={} tone={}",
        full_tones.max.db,
        full_tones.max.low,
        full_tones.max.high,
        full_tones.max.tone,
        full_tones.min.db,
        full_tones.min.low,
        full_tones.min.high,
        full_tones.min.tone
    );
    assert!(
        full_tones.max.db.abs() <= 0.10 && full_tones.min.db.abs() <= 0.10,
        "full_sweep 1 Hz tone sweep exceeded 0.10 dB"
    );
    for ext in [full_tones.max, full_tones.min] {
        let db = check_real_flat(48_000.0, ext.low, ext.high, ext.tone, "1Hz extrema", 0.10);
        worst_real_db = worst_real_db.max(db.abs());
    }

    // Real-render boundary matrix (including close splits and f32 corners).
    let pairs = [
        (20.0_f32, 1_000.0_f32),
        (20.0, 4_000.0),
        (20.0, 16_000.0),
        (41.0, 15_960.0),
        (200.0, 1_000.0),
        (200.0, 4_000.0),
        (500.0, 1_000.0),
        (500.0, 16_000.0),
    ];
    let real_tones = [
        20.0, 21.0, 41.0, 100.0, 200.0, 500.0, 610.0, 1_000.0, 2_000.0, 4_000.0, 4_182.0, 8_000.0,
        15_960.0, 16_000.0, 20_000.0,
    ];
    let mut real_worst = (0.0_f64, 0.0_f32, 0.0_f32, 0.0_f64);
    for &(low, high) in &pairs {
        for &tone in &real_tones {
            let db = check_real_flat(48_000.0, low, high, tone, "boundary", 0.10);
            worst_real_db = worst_real_db.max(db.abs());
            if db.abs() > real_worst.0.abs() {
                real_worst = (db, low, high, tone);
            }
        }
    }
    eprintln!(
        "full_sweep real renders 48k boundary worst {:+.5} dB at low={} high={} tone={}",
        real_worst.0, real_worst.1, real_worst.2, real_worst.3
    );

    // T2 wide tone sweep: neutral Mix 50% matches wet within 0.001 dB, Mix 0/100
    // and corrected wet stay within 0.10 dB, and neutral Delta cancels.
    let wet_values = base_values();
    let mut mix50 = base_values();
    mix50.mix = 0.5;
    let mut mix0 = base_values();
    mix0.mix = 0.0;
    let mut delta_values = base_values();
    delta_values.delta = true;

    let mut t2_tones: Vec<f64> = (20..=20_000).step_by(250).map(f64::from).collect();
    t2_tones.extend_from_slice(&T2_TONES);
    t2_tones.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t2_tones.dedup();
    let mut worst_mix_delta = 0.0_f64;
    let mut worst_delta_residual = 0.0_f32;
    for &tone in &t2_tones {
        let wet = level_db_at(&wet_values, tone, 48_000.0);
        let half = level_db_at(&mix50, tone, 48_000.0);
        let db0 = level_db_at(&mix0, tone, 48_000.0);
        let db100 = wet;
        assert!(
            wet.abs() <= 0.10,
            "full_sweep T2 wet tone {tone}: {wet:+.5}"
        );
        assert!(
            (half - wet).abs() <= 0.001,
            "full_sweep T2 mix50 tone {tone}: {half:+.5} vs wet {wet:+.5}"
        );
        assert!(
            half.abs() <= 0.10,
            "full_sweep T2 mix50 tone {tone}: {half:+.5}"
        );
        assert!(
            db0.abs() <= 0.10,
            "full_sweep T2 mix0 tone {tone}: {db0:+.5}"
        );
        assert!(
            db100.abs() <= 0.10,
            "full_sweep T2 wet tone {tone}: {db100:+.5}"
        );
        worst_mix_delta = worst_mix_delta.max((half - wet).abs());

        let input = sine_at(96_000, tone, 0.1, 48_000.0);
        let peak = residual_peak(&delta_values, &input);
        worst_delta_residual = worst_delta_residual.max(peak);
        assert!(
            peak <= 1e-6,
            "full_sweep T2 neutral Delta tone {tone}: residual {peak}"
        );
    }
    assert!(
        worst_mix_delta <= 0.001,
        "mix50-vs-wet drift {worst_mix_delta}"
    );
    eprintln!(
        "full_sweep T2: {} tones, worst |mix50-wet| {:.3e} dB, worst neutral Delta residual {:.3e}, worst real wet error {:.5} dB",
        t2_tones.len(),
        worst_mix_delta,
        worst_delta_residual,
        worst_real_db
    );
}
