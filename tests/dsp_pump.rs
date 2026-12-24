//! Pump dips the level just after a transient and leaves the rest alone.

use spectral_orgasm::dsp::transientshaper::TransientProcessor;

const RATE: f32 = 48_000.0;

/// Gain in dB that full Pump applies, per sample, compared with Pump off.
fn pump_gain_db(input: &[f32]) -> Vec<f32> {
    let make = || TransientProcessor::new(RATE, 5.0, 50.0, 20.0, 200.0);
    let (mut off, mut on) = (make(), make());
    on.set_pump(1.0);
    input
        .iter()
        .map(|&x| {
            let dry = off.process(x, 0.0, 0.0);
            let wet = on.process(x, 0.0, 0.0);
            if dry.abs() < 1.0e-4 {
                0.0
            } else {
                20.0 * (wet / dry).abs().log10()
            }
        })
        .collect()
}

/// A tone at `level(t)`, `seconds` long.
fn tone(frequency: f32, seconds: f32, level: impl Fn(f32) -> f32) -> Vec<f32> {
    (0..(seconds * RATE) as usize)
        .map(|i| {
            let t = i as f32 / RATE;
            level(t) * (std::f32::consts::TAU * frequency * t + 1.0).sin()
        })
        .collect()
}

/// Deepest dip between two times, in dB (0 or negative).
fn deepest(gain: &[f32], from_ms: f32, to_ms: f32) -> f32 {
    let at = |ms: f32| (ms * RATE / 1000.0) as usize;
    gain[at(from_ms)..at(to_ms)]
        .iter()
        .fold(0.0, |min: f32, &g| min.min(g))
}

/// A hit over a quieter tail, after silence.
fn hit() -> Vec<f32> {
    tone(1000.0, 1.0, |t| {
        if t < 0.01 {
            0.0
        } else {
            0.8 * (-(t - 0.01) / 0.03).exp() + 0.1 * (-(t - 0.01) / 0.6).exp()
        }
    })
}

#[test]
fn pump_dips_after_the_hit_and_recovers() {
    let gain = pump_gain_db(&hit());
    let onset = deepest(&gain, 10.0, 12.0);
    let after = deepest(&gain, 30.0, 150.0);
    let late = deepest(&gain, 800.0, 1000.0);
    println!("onset {onset:.1} dB, after {after:.1} dB, late {late:.2} dB");
    for ms in [
        11.0, 15.0, 20.0, 30.0, 50.0, 80.0, 120.0, 200.0, 300.0, 500.0,
    ] {
        println!("{ms:>5} ms {:6.1} dB", deepest(&gain, ms, ms + 2.0));
    }
    assert!(onset > -2.0, "the hit itself must stay: {onset} dB");
    assert!(after < -6.0, "no dip after the hit: {after} dB");
    assert!(late > -0.5, "the level must come back: {late} dB");
}

#[test]
fn pump_leaves_a_steady_tone_nearly_alone() {
    for frequency in [60.0, 200.0, 1000.0, 6000.0] {
        let gain = pump_gain_db(&tone(frequency, 2.0, |_| 0.5));
        let worst = deepest(&gain, 1000.0, 2000.0);
        println!("{frequency} Hz: {worst:.2} dB");
        assert!(worst > -1.5, "{frequency} Hz ducked by {worst} dB");
    }
}
