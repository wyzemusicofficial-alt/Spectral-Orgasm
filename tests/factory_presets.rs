//! Sanity limits for the shipped presets, rendered through the real plugin on a drum-like
//! signal. They guard against silent, runaway or clipping presets, not against taste.

use spectral_orgasm::presets::{factory_presets, ParamValue, Preset};

#[path = "common/plugin_host.rs"]
mod plugin_host;

use plugin_host::HostedPlugin;

const RATE: f32 = 48_000.0;

/// Hits every quarter second with a low body and a noise click, plus a quiet tail.
fn drums() -> Vec<f32> {
    let mut state: u32 = 0x1234_5678;
    (0..96_000)
        .map(|i| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = ((state >> 8) as f32 / 16_777_216.0 - 0.5) * 2.0;
            let age = (i % 12_000) as f32 / RATE;
            let body = (2.0 * std::f32::consts::PI * 70.0 * age).sin();
            0.35 * body * (-age / 0.08).exp()
                + 0.3 * noise * (-age / 0.006).exp()
                + 0.03 * noise * (-age / 0.15).exp()
        })
        .collect()
}

fn render(preset: Option<&Preset>) -> Vec<f32> {
    let mut plugin = HostedPlugin::new(RATE, 2);
    for (id, value) in preset.iter().flat_map(|preset| &preset.params) {
        let plain = match value {
            ParamValue::Float(v) => *v,
            ParamValue::Int(v) => *v as f32,
            ParamValue::Bool(v) => f32::from(u8::from(*v)),
        };
        plugin.set(id, plain);
    }
    let mut left = drums();
    let mut right = left.clone();
    for (l, r) in left.chunks_mut(512).zip(right.chunks_mut(512)) {
        plugin.process(&mut [l, r]);
    }
    left
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt()
}

fn decibels(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

#[test]
fn factory_presets_are_audible_and_at_sensible_levels() {
    let dry = render(None);
    for preset in factory_presets() {
        let wet = render(Some(&preset));
        let peak = wet.iter().fold(0.0_f32, |max, x| max.max(x.abs()));
        let loudness = decibels(rms(&wet) / rms(&dry));
        let difference: Vec<f32> = wet.iter().zip(&dry).map(|(a, b)| a - b).collect();
        let change = decibels(rms(&difference) / rms(&dry));
        println!(
            "{:<14} peak {:6.1} dBFS  loudness {loudness:+5.1} dB  change {change:+5.1} dB",
            preset.name,
            decibels(peak)
        );
        assert!(wet.iter().all(|x| x.is_finite()), "{}", preset.name);
        assert!(peak <= 1.0, "{} peaks over full scale", preset.name);
        assert!(loudness.abs() <= 6.0, "{} jumps in loudness", preset.name);
        assert!(change > -20.0, "{} barely changes the sound", preset.name);
    }
}
