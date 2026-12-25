//! Oversampling (2x / 4x) behaviour, latency and aliasing measurement gate.
//!
//! The aliasing measurement is `#[ignore]`d because it renders long FFT frames;
//! run it explicitly in release:
//!   cargo test --release --test dsp_oversampling -- --ignored --nocapture

use spectral_orgasm::dsp::chain::{
    BandValues, ClipParams, CombParams, ProcessingValues, SpectralProcessor,
};

#[path = "common/plugin_host.rs"]
mod plugin_host;

use plugin_host::HostedPlugin;

/// `process()` tells the host the latency when it changes, and only then.
#[test]
fn plugin_reports_latency_only_on_change() {
    let mut plugin = HostedPlugin::new(48_000.0, 2);
    let mut left = [0.1_f32; 64];
    let mut right = [0.1_f32; 64];
    let mut run_twice = |plugin: &mut HostedPlugin, oversample: f32| {
        plugin.set("oversample", oversample);
        for _ in 0..2 {
            plugin.process(&mut [&mut left[..], &mut right[..]]);
        }
        plugin.latency_reports()
    };

    assert_eq!(run_twice(&mut plugin, 0.0), Vec::<u32>::new());
    assert_eq!(run_twice(&mut plugin, 1.0), [32]);
    assert_eq!(run_twice(&mut plugin, 2.0), [32, 40]);
    assert_eq!(run_twice(&mut plugin, 0.0), [32, 40, 0]);
}

fn neutral_band(delay_ms: f32) -> BandValues {
    BandValues {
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
    }
}

fn neutral_values(oversample: u8) -> ProcessingValues {
    ProcessingValues {
        input_gain: 1.0,
        output_gain: 1.0,
        mix: 1.0,
        bands: [neutral_band(5.0), neutral_band(3.0), neutral_band(1.5)],
        low_freq: 200.0,
        high_freq: 4000.0,
        env_attack_ms: 5.0,
        env_release_ms: 50.0,
        env_time_scale: 1.0,
        env_slow_scale: 1.0,
        env_curve: 0.0,
        stereo_mode: 0,
        stereo_link: 0.0,
        oversample,
        web_mode: false,
        delta: false,
        safety_clip: false,
        dc_blocker: false,
        clip: ClipParams::default(),
        solo: [false; 3],
        bypass: [false; 3],
    }
}

fn render_mono_drive(values: &mut ProcessingValues, input: &[f32]) -> Vec<f32> {
    let mut processor = SpectralProcessor::new(44_100.0);
    let mut out = Vec::with_capacity(input.len());
    for chunk in input.chunks(512) {
        processor.prepare_block(values);
        for &sample in chunk {
            out.push(processor.process_mono_sample(sample, values));
        }
    }
    out
}

#[test]
fn unknown_oversample_value_behaves_like_off_bit_exactly() {
    let sr = 44_100.0_f32;
    let mut off = neutral_values(0);
    off.bands[0].attack = 9.0;
    off.web_mode = true;
    off.safety_clip = true;
    let mut unknown = off;
    unknown.oversample = 3;
    let mut wild = off;
    wild.oversample = 255;

    let input: Vec<f32> = (0..2048)
        .map(|n| {
            let t = n as f32 / sr;
            (std::f32::consts::TAU * 220.0 * t).sin() * 0.7
        })
        .collect();
    let a = render_mono_drive(&mut off, &input);
    let b = render_mono_drive(&mut unknown, &input);
    let c = render_mono_drive(&mut wild, &input);
    for n in 0..input.len() {
        assert_eq!(a[n].to_bits(), b[n].to_bits(), "unknown=3 differs at {n}");
        assert_eq!(a[n].to_bits(), c[n].to_bits(), "unknown=255 differs at {n}");
    }
}

fn impulse_peak(samples: &[f32]) -> usize {
    samples
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
        .map(|(i, _)| i)
        .unwrap()
}

#[test]
fn reported_latency_matches_impulse_peak_for_all_factors() {
    let mut baseline_offset = 0usize;
    for (factor, latency) in [(0_u8, 0_usize), (1, 32), (2, 40)] {
        let values = neutral_values(factor);
        let mut input = vec![0.0_f32; 256];
        input[4] = 1.0;
        let out = render_mono_drive(&mut values.clone(), &input);
        let peak_offset = impulse_peak(&out) - 4;
        if factor == 0 {
            baseline_offset = peak_offset;
        }
        // The neutral crossover adds a fixed 1-sample allpass peak offset; the
        // oversampling stages must add exactly the reported latency on top.
        assert!(
            peak_offset.abs_diff(baseline_offset + latency) <= 1,
            "mono impulse peak offset {peak_offset}, expected {} ± 1 for oversample={factor}",
            baseline_offset + latency
        );

        // Stereo left channel matches the mono path at neutral settings.
        let mut processor = SpectralProcessor::new(44_100.0);
        processor.prepare_block(&values);
        let mut left = Vec::new();
        for &sample in &input {
            let (l, _) = processor.process_stereo_sample(sample, sample, &values);
            left.push(l);
        }
        let stereo_offset = impulse_peak(&left) - 4;
        assert!(
            stereo_offset.abs_diff(baseline_offset + latency) <= 1,
            "stereo impulse peak offset {stereo_offset}, expected {} ± 1 for oversample={factor}",
            baseline_offset + latency
        );
    }
}

#[test]
fn latency_tracks_factor_and_rate_cap() {
    let mut values = neutral_values(2);
    let mut processor = SpectralProcessor::new(44_100.0);
    processor.prepare_block(&values);
    assert_eq!(processor.latency_samples(), 40);
    values.oversample = 1;
    processor.prepare_block(&values);
    assert_eq!(processor.latency_samples(), 32);
    values.oversample = 0;
    processor.prepare_block(&values);
    assert_eq!(processor.latency_samples(), 0);

    // 4x at 384 kHz would be 1.536 MHz > 768 kHz cap, so it falls back to 2x.
    let mut capped = SpectralProcessor::new(384_000.0);
    values.oversample = 2;
    capped.prepare_block(&values);
    assert_eq!(capped.latency_samples(), 32);

    // 2x at 768 kHz is also refused: stays off with zero latency.
    let mut top = SpectralProcessor::new(768_000.0);
    values.oversample = 1;
    top.prepare_block(&values);
    assert_eq!(top.latency_samples(), 0);
}

#[test]
fn enabled_oversampling_changes_output_but_stays_bounded() {
    let values_off = neutral_values(0);
    let mut values_2x = neutral_values(1);
    values_2x.bands[0].attack = 12.0;
    values_2x.safety_clip = true;
    values_2x.clip = ClipParams::from_db(false, -6.0, 0.0, 0.0);
    let mut values_4x = values_2x;
    values_4x.oversample = 2;
    let mut off_same_settings = values_2x;
    off_same_settings.oversample = 0;

    let input: Vec<f32> = (0..4096)
        .map(|n| {
            let t = n as f32 / 44_100.0;
            (std::f32::consts::TAU * 6_300.0 * t).sin() * 0.9
        })
        .collect();
    let off = render_mono_drive(&mut off_same_settings, &input);
    let x2 = render_mono_drive(&mut values_2x, &input);
    let x4 = render_mono_drive(&mut values_4x, &input);
    let mut differs_2x = false;
    let mut differs_4x = false;
    for n in 0..input.len() {
        assert!(x2[n].is_finite() && x2[n].abs() <= 2.0);
        assert!(x4[n].is_finite() && x4[n].abs() <= 2.0);
        if x2[n].to_bits() != off[n].to_bits() {
            differs_2x = true;
        }
        if x4[n].to_bits() != off[n].to_bits() {
            differs_4x = true;
        }
    }
    assert!(differs_2x, "2x should differ from off once active");
    assert!(differs_4x, "4x should differ from off once active");
    // Off is still the default reference.
    let _ = values_off;
}

// ── Aliasing measurement gate ───────────────────────────────────────────────

const SR: f64 = 44_100.0;
const FFT_LEN: usize = 65_536;
const WARMUP: usize = 44_100; // 1 s to settle envelopes / comb feedback

/// 6.3 kHz tone at -1 dBFS RMS (peak ≈ +2 dBFS), so the default 0 dBFS hard clip
/// is driven into clipping. (Peak-normalized -1 dBFS = 0.891 never reaches a 1.0
/// clip threshold, so a literal peak reading would not exercise the stage.)
// Use 6.173 kHz rather than the proposal's literal 6.3 kHz: 6.3 kHz is exactly
// 44.1/7, so every folded harmonic of the clipping tone lands on another harmonic
// and aliasing cannot be separated from genuine harmonic distortion. 6.173 kHz
// keeps the same high-audio-band regime while making folded components inharmonic.
// (The literal 6.3 kHz probe is also recorded in the implementation notes.)
const TONE_HZ: f64 = 6_173.0;
const TONE_PEAK_RMS_DBFS: f64 = -1.0;

fn tone_peak() -> f64 {
    std::f64::consts::SQRT_2 * 10.0_f64.powf(TONE_PEAK_RMS_DBFS / 20.0)
}

fn render_fft_frame(values: &mut ProcessingValues) -> Vec<f32> {
    let total = WARMUP + FFT_LEN;
    let mut processor = SpectralProcessor::new(SR as f32);
    let mut frame = Vec::with_capacity(FFT_LEN);
    let peak = tone_peak();
    for chunk_start in (0..total).step_by(512) {
        let end = (chunk_start + 512).min(total);
        processor.prepare_block(values);
        for n in chunk_start..end {
            let phase = std::f64::consts::TAU * TONE_HZ * n as f64 / SR;
            let x = (peak * phase.sin()) as f32;
            let out = processor.process_mono_sample(x, values);
            if n >= WARMUP {
                frame.push(out);
            }
        }
    }
    frame
}

struct SpectrumMetrics {
    /// Largest absolute sample in the rendered FFT frame.
    peak: f32,
    /// Total non-fundamental energy in 20 Hz..20 kHz (dBFS RMS).
    energy_db: f64,
    /// Non-harmonic (aliasing / intermodulation) energy in 20 Hz..20 kHz (dBFS RMS).
    inharmonic_energy_db: f64,
    /// Highest bin outside the source harmonics too (dBFS amplitude).
    worst_inharmonic_db: f64,
    /// Frequency of the worst inharmonic spur.
    worst_inharmonic_hz: f64,
}

fn blackman_harris(n: usize) -> Vec<f64> {
    let a0 = 0.35875;
    let a1 = 0.48829;
    let a2 = 0.14128;
    let a3 = 0.01168;
    (0..n)
        .map(|i| {
            let x = std::f64::consts::TAU * i as f64 / (n - 1) as f64;
            a0 - a1 * x.cos() + a2 * (2.0 * x).cos() - a3 * (3.0 * x).cos()
        })
        .collect()
}

fn analyze(frame: &[f32]) -> SpectrumMetrics {
    let n = frame.len();
    assert_eq!(n, FFT_LEN);
    let window = blackman_harris(n);
    let coherent_gain: f64 = window.iter().sum();
    let mut input: Vec<f64> = frame
        .iter()
        .zip(&window)
        .map(|(&x, &w)| f64::from(x) * w)
        .collect();

    let mut planner = realfft::RealFftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(n);
    let mut spectrum = fft.make_output_vec();
    fft.process(&mut input, &mut spectrum).unwrap();

    let bin_hz = SR / n as f64;
    let min_bin = (20.0 / bin_hz).ceil() as usize;
    let max_bin = (20_000.0 / bin_hz).floor() as usize;
    let fundamental = TONE_HZ / bin_hz;
    let fundamental_bin = fundamental.round() as usize;
    // Blackman-Harris main lobe + small skirt.
    let fundamental_mask = 16;
    let harmonic_mask = 16;

    let amplitude = |bin: usize| -> f64 {
        let c = spectrum[bin];
        2.0 * c.re.hypot(c.im) / coherent_gain
    };

    let mut total_energy = 0.0_f64;
    let mut inharmonic_energy = 0.0_f64;
    let mut worst_inharmonic = 0.0_f64;
    let mut worst_inharmonic_hz = 0.0_f64;

    for bin in min_bin..=max_bin.min(spectrum.len() - 1) {
        let hz = bin as f64 * bin_hz;
        let amp = amplitude(bin);
        let nearest_harmonic = (hz / TONE_HZ).round().max(1.0);
        let on_harmonic = (hz - nearest_harmonic * TONE_HZ).abs() <= harmonic_mask as f64 * bin_hz;
        let on_fundamental = bin.abs_diff(fundamental_bin) <= fundamental_mask;
        if on_fundamental {
            continue;
        }
        total_energy += amp * amp;
        if !on_harmonic {
            inharmonic_energy += amp * amp;
            if amp > worst_inharmonic {
                worst_inharmonic = amp;
                worst_inharmonic_hz = hz;
            }
        }
    }

    let db = |amp: f64| 20.0 * amp.max(1e-15).log10();
    SpectrumMetrics {
        peak: frame.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs())),
        energy_db: 10.0 * total_energy.max(1e-30).log10(),
        inharmonic_energy_db: 10.0 * inharmonic_energy.max(1e-30).log10(),
        worst_inharmonic_db: db(worst_inharmonic),
        worst_inharmonic_hz,
    }
}

fn scenario_clip(factor: u8) -> ProcessingValues {
    let mut values = neutral_values(factor);
    values.safety_clip = true;
    values.clip = ClipParams::from_db(false, 0.0, 0.0, 0.0);
    values
}

fn scenario_web(factor: u8) -> ProcessingValues {
    let mut values = neutral_values(factor);
    values.input_gain = 10.0_f32.powf(12.0 / 20.0);
    values.web_mode = true;
    for band in &mut values.bands {
        band.comb.feedback = 0.95;
    }
    values
}

#[test]
#[ignore = "developer measurement gate: run in release with --ignored --nocapture"]
fn aliasing_measurement_gate() {
    for (name, build) in [
        (
            "safety_clip 0dBFS hard",
            scenario_clip as fn(u8) -> ProcessingValues,
        ),
        (
            "web feedback 0.95 +12dB",
            scenario_web as fn(u8) -> ProcessingValues,
        ),
    ] {
        println!("\n=== {name} ===");
        println!(
            "{:>7} | {:>11} | {:>11} | {:>11} | {:>11} | {:>10} | {:>7}",
            "factor",
            "energy dBFS",
            "inharm dBFS",
            "worst inhar",
            "worst Hz",
            "in-harm vs off",
            "peak"
        );
        let mut baseline: Option<SpectrumMetrics> = None;
        let mut improvements = [0.0_f64; 2];
        let mut inharmonic_improvements = [0.0_f64; 2];
        for (index, factor) in [0_u8, 1, 2].into_iter().enumerate() {
            let mut values = build(factor);
            let frame = render_fft_frame(&mut values);
            let metrics = analyze(&frame);
            let improvement = if let Some(base) = &baseline {
                base.worst_inharmonic_db - metrics.worst_inharmonic_db
            } else {
                0.0
            };
            let energy_improvement = if let Some(base) = &baseline {
                base.inharmonic_energy_db - metrics.inharmonic_energy_db
            } else {
                0.0
            };
            println!(
                "{:>7} | {:>11.2} | {:>11.2} | {:>11.2} | {:>11.1} | {:>+10.2} | {:>7.4}",
                if factor == 0 {
                    "off".to_string()
                } else if factor == 1 {
                    "2x".to_string()
                } else {
                    "4x".to_string()
                },
                metrics.energy_db,
                metrics.inharmonic_energy_db,
                metrics.worst_inharmonic_db,
                metrics.worst_inharmonic_hz,
                energy_improvement,
                metrics.peak
            );
            if index == 0 {
                baseline = Some(metrics);
            } else {
                improvements[index - 1] = improvement;
                inharmonic_improvements[index - 1] = energy_improvement;
            }
        }
        println!(
            "worst inharmonic spur improvement: 2x {:.2} dB, 4x {:.2} dB; non-harmonic energy improvement: 2x {:.2} dB, 4x {:.2} dB",
            improvements[0], improvements[1], inharmonic_improvements[0], inharmonic_improvements[1]
        );
        // Gate from docs/proposals/04-oversampling.md §7 item 2: non-harmonic
        // energy must improve by >= 10 dB at 2x and >= 15 dB at 4x.
        assert!(
            inharmonic_improvements[0] >= 10.0,
            "{name}: 2x non-harmonic energy improvement {:.2} dB < 10 dB gate",
            inharmonic_improvements[0]
        );
        assert!(
            inharmonic_improvements[1] >= 15.0,
            "{name}: 4x non-harmonic energy improvement {:.2} dB < 15 dB gate",
            inharmonic_improvements[1]
        );
    }
}
