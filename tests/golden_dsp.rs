//! Deterministic golden-render tests for the DSP chain.
//!
//! These render fixed signals through `SpectralProcessor` for a matrix of settings and
//! compare a 64-bit FNV-1a hash of the output samples against `tests/golden/hashes.golden`.
//! Tier A changes (behavior-preserving) must keep every hash unchanged. Tier B changes
//! (comb delay interpolation) must deliberately regenerate the affected web-on hashes and
//! record why in the commit message.
//!
//! Regenerate the reference file with:
//! `cargo test --test golden_dsp -- --ignored regenerate_golden`

use std::collections::BTreeMap;

use spectral_orgasm::dsp::chain::{
    BandValues, ClipParams, CombParams, ProcessingValues, SpectralProcessor,
};

const SAMPLE_RATES: [u32; 2] = [44_100, 48_000];
const CHUNK_SIZES: [usize; 4] = [1, 31, 64, 512];
const SIGNAL_LEN: usize = 4096;

#[derive(Clone, Copy)]
struct Config {
    name: &'static str,
    values: ProcessingValues,
    mono: bool,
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

fn configs() -> Vec<Config> {
    let mut out = Vec::new();
    let mut push = |name: &'static str, f: &dyn Fn(&mut ProcessingValues)| {
        let mut values = base_values();
        f(&mut values);
        out.push(Config {
            name,
            values,
            mono: false,
        });
    };

    push("default", &|_| {});
    push("low_attack_p12", &|v| v.bands[0].attack = 12.0);
    push("low_attack_m12", &|v| v.bands[0].attack = -12.0);
    push("low_sustain_p12", &|v| v.bands[0].sustain = 12.0);
    push("low_sustain_m12", &|v| v.bands[0].sustain = -12.0);
    push("mid_attack_p12", &|v| v.bands[1].attack = 12.0);
    push("mid_attack_m12", &|v| v.bands[1].attack = -12.0);
    push("mid_sustain_p12", &|v| v.bands[1].sustain = 12.0);
    push("mid_sustain_m12", &|v| v.bands[1].sustain = -12.0);
    push("high_attack_p12", &|v| v.bands[2].attack = 12.0);
    push("high_attack_m12", &|v| v.bands[2].attack = -12.0);
    push("high_sustain_p12", &|v| v.bands[2].sustain = 12.0);
    push("high_sustain_m12", &|v| v.bands[2].sustain = -12.0);
    push("web", &|v| v.web_mode = true);
    push("delta", &|v| v.delta = true);
    push("solo_low", &|v| v.solo = [true, false, false]);
    push("bypass_mid", &|v| v.bypass = [false, true, false]);
    push("mix_0", &|v| v.mix = 0.0);
    push("mix_50", &|v| v.mix = 0.5);
    push("safety_clip", &|v| {
        v.safety_clip = true;
        v.clip = ClipParams::from_db(false, 0.0, 0.0, 0.0);
    });
    push("dc_blocker", &|v| v.dc_blocker = true);
    // Phase 8 / ADR-0014: global envelope shaping (defaults stay bit-exact).
    // Use non-neutral attack so the envelope actually shapes the signal.
    push("env_time_scale_0p5", &|v| {
        v.env_time_scale = 0.5;
        v.bands[0].attack = 12.0;
        v.bands[1].attack = 12.0;
        v.bands[2].attack = 12.0;
    });
    push("env_time_scale_2", &|v| {
        v.env_time_scale = 2.0;
        v.bands[0].attack = 12.0;
        v.bands[1].attack = 12.0;
        v.bands[2].attack = 12.0;
    });
    push("env_curve_1", &|v| {
        v.env_curve = 1.0;
        v.bands[0].attack = 12.0;
        v.bands[1].attack = 12.0;
        v.bands[2].attack = 12.0;
    });

    // Phase 9 / ADR-0015: stereo detection modes. Appended after the untouched default
    // matrix so every pre-Phase-9 hash stays in place.
    push("linked_100", &|v| {
        v.stereo_mode = 1;
        v.stereo_link = 1.0;
        v.bands[0].attack = 12.0;
        v.bands[1].attack = 9.0;
        v.bands[2].attack = 6.0;
        v.bands[1].sustain = -6.0;
    });
    push("mid_side", &|v| {
        v.stereo_mode = 2;
        v.bands[0].attack = 12.0;
        v.bands[1].attack = 9.0;
        v.bands[2].sustain = -6.0;
    });

    // Phase 10: optional oversampling (off default stays byte-identical above).
    push("oversample_2x", &|v| {
        v.oversample = 1;
        v.bands[0].attack = 12.0;
        v.bands[1].sustain = -6.0;
        v.safety_clip = true;
    });
    push("oversample_4x", &|v| {
        v.oversample = 2;
        v.bands[1].attack = 9.0;
        v.bands[2].attack = 6.0;
        v.web_mode = true;
    });

    let mut mono = base_values();
    mono.bands[0].attack = 6.0;
    mono.bands[1].sustain = -3.0;
    out.push(Config {
        name: "mono",
        values: mono,
        mono: true,
    });

    out
}

#[derive(Clone, Copy)]
enum Signal {
    Impulse,
    Sine1k,
    NoiseBurst,
    Silence,
    Square200,
}

impl Signal {
    fn name(self) -> &'static str {
        match self {
            Signal::Impulse => "impulse",
            Signal::Sine1k => "sine1k",
            Signal::NoiseBurst => "noiseburst",
            Signal::Silence => "silence",
            Signal::Square200 => "square200",
        }
    }

    fn render(self, sample_rate: f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(SIGNAL_LEN);
        let mut noise_state: u32 = 0x2545_F491;

        for i in 0..SIGNAL_LEN {
            let t = i as f32 / sample_rate;
            let sample = match self {
                Signal::Impulse => {
                    if i == 0 {
                        1.0
                    } else {
                        0.0
                    }
                }
                Signal::Sine1k => 0.5 * (2.0 * std::f32::consts::PI * 1_000.0 * t).sin(),
                Signal::NoiseBurst => {
                    noise_state = noise_state
                        .wrapping_mul(1_664_525)
                        .wrapping_add(1_013_904_223);
                    let noise = ((noise_state >> 8) as f32 / 16_777_216.0 - 0.5) * 2.0;
                    let start = 100usize;
                    if i < start {
                        0.0
                    } else {
                        let age = (i - start) as f32 / sample_rate;
                        noise * 0.8 * (-age / 0.05).exp()
                    }
                }
                Signal::Silence => 0.0,
                Signal::Square200 => {
                    if (2.0 * std::f32::consts::PI * 200.0 * t).sin() >= 0.0 {
                        0.8
                    } else {
                        -0.8
                    }
                }
            };
            out.push(sample);
        }

        out
    }
}

const SIGNALS: [Signal; 5] = [
    Signal::Impulse,
    Signal::Sine1k,
    Signal::NoiseBurst,
    Signal::Silence,
    Signal::Square200,
];

fn hash_f32s(samples: &[f32]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for sample in samples {
        for byte in sample.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

fn render(sample_rate: u32, chunk_size: usize, signal: Signal, config: &Config) -> Vec<f32> {
    let sr = sample_rate as f32;
    let input = signal.render(sr);
    let mut processor = SpectralProcessor::new(sr);
    let mut out = Vec::new();
    let values = config.values;

    for chunk in input.chunks(chunk_size) {
        processor.prepare_block(&values);
        for &sample in chunk {
            if config.mono {
                out.push(processor.process_mono_sample(sample, &values));
            } else {
                let (left, right) = processor.process_stereo_sample(sample, sample * 0.7, &values);
                out.push(left);
                out.push(right);
            }
        }
    }

    out
}

fn all_hashes() -> BTreeMap<String, u64> {
    let mut map = BTreeMap::new();

    for &sample_rate in &SAMPLE_RATES {
        for &chunk_size in &CHUNK_SIZES {
            for signal in SIGNALS {
                for config in configs() {
                    let name = format!(
                        "{}_{}_chunk{}_{}",
                        signal.name(),
                        sample_rate,
                        chunk_size,
                        config.name
                    );
                    let output = render(sample_rate, chunk_size, signal, &config);
                    map.insert(name, hash_f32s(&output));
                }
            }
        }
    }

    map
}

fn parse_golden(text: &str) -> BTreeMap<String, u64> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, hash) = line
            .split_once(' ')
            .unwrap_or_else(|| panic!("malformed golden line: {line}"));
        map.insert(
            name.to_owned(),
            u64::from_str_radix(hash, 16)
                .unwrap_or_else(|_| panic!("malformed golden hash: {line}")),
        );
    }
    map
}

#[test]
fn golden_dsp_matches_reference() {
    let expected = parse_golden(include_str!("golden/hashes.golden"));
    let actual = all_hashes();

    let mut failures = Vec::new();
    for (name, expected_hash) in &expected {
        match actual.get(name) {
            Some(actual_hash) if actual_hash == expected_hash => {}
            Some(actual_hash) => failures.push(format!(
                "{name}: expected {expected_hash:016x}, got {actual_hash:016x}"
            )),
            None => failures.push(format!("{name}: missing from actual render")),
        }
    }
    for name in actual.keys() {
        if !expected.contains_key(name) {
            failures.push(format!("{name}: not present in golden file"));
        }
    }

    assert!(
        failures.is_empty(),
        "{} golden mismatch(es):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
#[ignore = "developer utility: regenerates tests/golden/hashes.golden"]
fn regenerate_golden() {
    let map = all_hashes();
    let mut text = String::from(
        "# Generated by `cargo test --test golden_dsp -- --ignored regenerate_golden`\n\
         # Format: <case name> <64-bit FNV-1a hash in hex>\n",
    );
    for (name, hash) in map {
        text.push_str(&format!("{name} {hash:016x}\n"));
    }
    std::fs::write("tests/golden/hashes.golden", text).expect("write tests/golden/hashes.golden");
}
