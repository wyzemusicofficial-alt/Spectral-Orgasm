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
//!
//! The `plugin_*` tests at the end drive the real `SpectralOrgasm::process()`, so they also
//! pin which parameter reaches which DSP setting. Their hashes are kept separately in
//! `tests/golden/plugin_hashes.golden`.

use std::collections::BTreeMap;

use spectral_orgasm::dsp::chain::{
    BandValues, ClipParams, CombParams, ProcessingValues, SpectralProcessor,
};

#[path = "common/plugin_host.rs"]
mod plugin_host;

use plugin_host::HostedPlugin;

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

// ── Through the real plugin ─────────────────────────────────────────────────

const PLUGIN_RATES: [u32; 3] = [44_100, 48_000, 96_000];
/// 0 stands for irregular block sizes.
const PLUGIN_BLOCKS: [usize; 5] = [1, 64, 512, 2048, 0];
const IRREGULAR_BLOCKS: [usize; 7] = [1, 7, 480, 33, 1024, 2, 256];
const SINGLE_PARAM_LEN: usize = 8192;
const PLUGIN_SIGNALS: [&str; 6] = [
    "impulse",
    "step",
    "sweep",
    "noise",
    "drums",
    "silence_burst",
];

/// A setting in which every parameter has an audible effect.
const AUDIBLE_BASE: [(&str, f32); 17] = [
    ("low_attack", 9.0),
    ("mid_attack", 6.0),
    ("high_attack", -6.0),
    ("low_sustain", -4.0),
    ("mid_sustain", 5.0),
    ("high_sustain", 8.0),
    ("low_gain", 2.0),
    ("mid_gain", -2.0),
    ("high_gain", 3.0),
    ("web_mode", 1.0),
    ("stereo_mode", 1.0),
    ("stereo_link", 50.0),
    ("safety_clip", 1.0),
    ("clip_soft", 1.0),
    ("clip_threshold", -12.0),
    ("clip_knee", 6.0),
    ("clip_ceiling", -3.0),
];

/// Short bursts of noise and low sine every 1500 frames, like a drum pattern.
fn drums(len: usize, sample_rate: f32) -> Vec<f32> {
    let mut noise_state: u32 = 0x1234_5678;
    (0..len)
        .map(|i| {
            noise_state = noise_state
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            let noise = ((noise_state >> 8) as f32 / 16_777_216.0 - 0.5) * 2.0;
            let age = (i % 1500) as f32 / sample_rate;
            let body = (2.0 * std::f32::consts::PI * 110.0 * age).sin();
            0.5 * body * (-age / 0.02).exp() + 0.4 * noise * (-age / 0.004).exp()
        })
        .collect()
}

fn plugin_signal(name: &str, sample_rate: f32) -> Vec<f32> {
    let len = SIGNAL_LEN;
    match name {
        "impulse" => Signal::Impulse.render(sample_rate),
        "noise" => Signal::NoiseBurst.render(sample_rate),
        "drums" => drums(len, sample_rate),
        "step" => (0..len).map(|i| if i < 256 { 0.0 } else { 0.5 }).collect(),
        "sweep" => {
            let mut phase = 0.0_f32;
            (0..len)
                .map(|i| {
                    let freq = 20.0 * 900.0_f32.powf(i as f32 / len as f32);
                    phase += 2.0 * std::f32::consts::PI * freq / sample_rate;
                    0.5 * phase.sin()
                })
                .collect()
        }
        "silence_burst" => {
            let burst = drums(len, sample_rate);
            (0..len)
                .map(|i| if i < 3000 { 0.0 } else { burst[i - 3000] })
                .collect()
        }
        other => panic!("unknown signal {other}"),
    }
}

/// Parameter changes applied at the first block boundary at or after the frame.
type Changes = &'static [(usize, &'static [(&'static str, f32)])];

struct Scenario {
    name: &'static str,
    channels: u32,
    setup: fn(&mut HostedPlugin),
    changes: Changes,
}

fn audible_base(plugin: &mut HostedPlugin) {
    for (id, value) in AUDIBLE_BASE {
        plugin.set(id, value);
    }
}

fn scenarios() -> Vec<Scenario> {
    fn stereo(name: &'static str, setup: fn(&mut HostedPlugin)) -> Scenario {
        Scenario {
            name,
            channels: 2,
            setup,
            changes: &[],
        }
    }

    vec![
        stereo("defaults", |_| {}),
        stereo("range_low", |p| {
            for id in p.param_ids() {
                p.set_normalized(&id, 0.0);
            }
            // Above mute and fully wet, so the low ends are not silent or bypassed.
            p.set_normalized("input_gain", 0.25);
            p.set_normalized("output_gain", 0.25);
            p.set_normalized("mix", 1.0);
        }),
        stereo("range_high", |p| {
            for id in p.param_ids() {
                p.set_normalized(&id, 1.0);
            }
            // Pump came later: held off so this case keeps its original reference.
            for id in ["low_pump", "mid_pump", "high_pump"] {
                p.set(id, 0.0);
            }
        }),
        stereo("pump", |p| {
            audible_base(p);
            p.set("web_mode", 0.0);
            for id in ["low_pump", "mid_pump", "high_pump"] {
                p.set(id, 100.0);
            }
        }),
        stereo("linked_web", audible_base),
        stereo("independent", |p| {
            audible_base(p);
            p.set("stereo_mode", 0.0);
        }),
        stereo("mid_side", |p| {
            audible_base(p);
            p.set("stereo_mode", 2.0);
        }),
        stereo("web_off", |p| {
            audible_base(p);
            p.set("web_mode", 0.0);
        }),
        stereo("delta", |p| {
            audible_base(p);
            p.set("delta", 1.0);
        }),
        stereo("oversample_2x", |p| {
            audible_base(p);
            p.set("oversample", 1.0);
        }),
        stereo("oversample_4x", |p| {
            audible_base(p);
            p.set("oversample", 2.0);
        }),
        Scenario {
            name: "mid_render",
            channels: 2,
            setup: audible_base,
            changes: &[
                (
                    1000,
                    &[
                        ("web_mode", 0.0),
                        ("low_attack", -12.0),
                        ("stereo_mode", 2.0),
                    ],
                ),
                (
                    2000,
                    &[("web_mode", 1.0), ("oversample", 2.0), ("low_freq", 120.0)],
                ),
                (
                    3000,
                    &[
                        ("oversample", 0.0),
                        ("mid_solo", 1.0),
                        ("input_gain", -12.0),
                    ],
                ),
            ],
        },
        Scenario {
            name: "mono",
            channels: 1,
            setup: audible_base,
            changes: &[],
        },
    ]
}

/// Render `input` through an already set-up plugin. The right channel is a delayed,
/// quieter copy, so mid/side and linked detection have something to work on.
fn render_hosted(
    plugin: &mut HostedPlugin,
    input: &[f32],
    channels: u32,
    block: usize,
    changes: Changes,
) -> Vec<f32> {
    let mut left = input.to_vec();
    let mut right: Vec<f32> = (0..input.len())
        .map(|i| if i < 3 { 0.0 } else { 0.7 * input[i - 3] })
        .collect();
    let mut start = 0;
    let mut blocks_done = 0;
    let mut next_change = 0;

    while start < input.len() {
        while next_change < changes.len() && changes[next_change].0 <= start {
            for &(id, value) in changes[next_change].1 {
                plugin.set(id, value);
            }
            next_change += 1;
        }
        let size = if block == 0 {
            IRREGULAR_BLOCKS[blocks_done % IRREGULAR_BLOCKS.len()]
        } else {
            block
        };
        let end = (start + size).min(input.len());
        if channels == 2 {
            plugin.process(&mut [&mut left[start..end], &mut right[start..end]]);
        } else {
            plugin.process(&mut [&mut left[start..end]]);
        }
        start = end;
        blocks_done += 1;
    }

    if channels == 2 {
        left.extend(right);
    }
    left
}

fn single_param_hashes(map: &mut BTreeMap<String, u64>) {
    let input = drums(SINGLE_PARAM_LEN, 48_000.0);
    let render = |changed: Option<&str>| {
        let mut plugin = HostedPlugin::new(48_000.0, 2);
        audible_base(&mut plugin);
        if let Some(id) = changed {
            let from = plugin.normalized(id);
            let to = if plugin.is_toggle(id) {
                1.0 - from
            } else if from < 0.5 {
                from + 0.3
            } else {
                from - 0.3
            };
            plugin.set_normalized(id, to);
        }
        hash_f32s(&render_hosted(&mut plugin, &input, 2, 512, &[]))
    };

    let base = render(None);
    map.insert("param_base".to_owned(), base);
    let ids = HostedPlugin::new(48_000.0, 2).param_ids();
    assert_eq!(ids.len(), 60);
    for id in ids {
        let hash = render(Some(&id));
        assert_ne!(hash, base, "changing {id} had no audible effect");
        map.insert(format!("param_{id}"), hash);
    }
}

fn scenario_hashes(map: &mut BTreeMap<String, u64>) {
    for scenario in scenarios() {
        for rate in PLUGIN_RATES {
            for signal in PLUGIN_SIGNALS {
                let input = plugin_signal(signal, rate as f32);
                for block in PLUGIN_BLOCKS {
                    let mut plugin = HostedPlugin::new(rate as f32, scenario.channels);
                    (scenario.setup)(&mut plugin);
                    let output = render_hosted(
                        &mut plugin,
                        &input,
                        scenario.channels,
                        block,
                        scenario.changes,
                    );
                    let name = format!("{}_{signal}_{rate}_block{block}", scenario.name);
                    map.insert(name, hash_f32s(&output));
                }
            }
        }
    }
}

fn assert_matches(expected: &str, prefix_is_param: bool, actual: BTreeMap<String, u64>) {
    let mut expected = parse_golden(expected);
    expected.retain(|name, _| name.starts_with("param_") == prefix_is_param);
    let differing: Vec<&String> = expected
        .keys()
        .chain(actual.keys())
        .filter(|name| expected.get(*name) != actual.get(*name))
        .collect();
    assert!(
        differing.is_empty(),
        "{} plugin golden mismatch(es), first: {:?}",
        differing.len(),
        &differing[..differing.len().min(10)]
    );
}

#[test]
fn plugin_single_parameters_match_reference() {
    let mut actual = BTreeMap::new();
    single_param_hashes(&mut actual);
    assert_matches(include_str!("golden/plugin_hashes.golden"), true, actual);
}

#[test]
fn plugin_scenarios_match_reference() {
    let mut actual = BTreeMap::new();
    scenario_hashes(&mut actual);
    assert_matches(include_str!("golden/plugin_hashes.golden"), false, actual);
}

#[test]
#[ignore = "developer utility: regenerates tests/golden/plugin_hashes.golden"]
fn regenerate_plugin_golden() {
    let mut map = BTreeMap::new();
    single_param_hashes(&mut map);
    scenario_hashes(&mut map);
    let mut text = String::from(
        "# Generated by `cargo test --test golden_dsp -- --ignored regenerate_plugin_golden`\n\
         # Format: <case name> <64-bit FNV-1a hash in hex>\n",
    );
    for (name, hash) in map {
        text.push_str(&format!("{name} {hash:016x}\n"));
    }
    std::fs::write("tests/golden/plugin_hashes.golden", text)
        .expect("write tests/golden/plugin_hashes.golden");
}
