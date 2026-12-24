---
title: Parameter Architecture
role: architecture
verification: verified
verified_on: 2026-12-22
sources: [src/params.rs, src/lib.rs, src/presets/, src/dsp/chain.rs, src/dsp/band.rs, src/gui/widgets/toggles.rs, tests/dsp_stereo_modes.rs]
---

# Parameter Architecture

All host parameters of `SpectralOrgasmParams` (`src/params.rs`, `#[derive(Params)]`),
as verified 2026-12-22. **60 parameters total: 47 `FloatParam` + 11 `BoolParam` +
2 `IntParam`.**

Conventions (verified):
- **IDs** are snake_case strings (`#[id = "low_freq"]`) — stable identifiers used by host
  automation **and** as JSON keys in presets (`src/presets/`). Changing an ID breaks
  both existing sessions and saved presets.
- **Smoothers**: `SmoothingStyle::Linear(ms)` for dB/% values, `Logarithmic(ms)` for
  frequency/time/delay/mult values (strictly-positive ranges). The smoother value is what
  `process()` reads via `FloatParam::value()`.
- Helpers at the bottom of `params.rs`: `db_param`, `gain_db_param`, `delay_param`,
  `feedback_param`, `mix_percent_param`, `envelope_mult_param`, `clip_db_param`,
  `env_scale_param`, `env_curve_param`, `stereo_mode_param`, `oversample_param`,
  `stereo_link_param`.
- `stereo_mode` and `oversample` are `IntParam`s (precedent for enum-style params); both
  define `with_value_to_string` / `with_string_to_value` (case-insensitive mode names and
  numeric strings). `oversample` is also `.non_automatable()` because a factor change
  alters latency and requires a host restart.

## Crossover (2 float)

| ID | Label | Default | Range | Smoothing | Unit |
|---|---|---|---|---|---|
| `low_freq` | Low Crossover | 200 | 20–500, skew 0.5 | Log 5 ms | Hz |
| `high_freq` | High Crossover | 4000 | 1000–16000, skew 0.5 | Log 5 ms | Hz |

## Per-band transient + gain (9 float) — `-24…+24 dB`, Linear 5 ms

| ID | Label | Default |
|---|---|---|
| `low_attack` / `low_sustain` / `low_gain` | Low Attack / Sustain / Gain | 0.0 |
| `mid_attack` / `mid_sustain` / `mid_gain` | Mid Attack / Sustain / Gain | 0.0 |
| `high_attack` / `high_sustain` / `high_gain` | High Attack / Sustain / Gain | 0.0 |

## Per-band Pump (3 float) - 0-100 %, default 0 (see ADR-0022)

`low_pump`, `mid_pump`, `high_pump`. Dips the level just after a transient; 0 % is bit-identical
to no Pump. No smoother; read once per block.

## Envelope base times (2 float)

| ID | Default | Range | Smoothing | Unit |
|---|---|---|---|---|
| `attack_time` | 5.0 | 0.1–100, skew 0.25 | Log 5 ms | ms |
| `release_time` | 50.0 | 10–500, skew 0.25 | Log 5 ms | ms |

## Per-band envelope multipliers (12 float) — 0.1–10×, skew 0.5, Log 5 ms

Multiply the base times per band (`ChannelProcessor::apply_block` →
`BandState::apply_block` in `src/dsp/band.rs`; the last input per band is grouped into
`BandValues` in `src/snapshot.rs`).
Defaults: `*_fast_attack_mult` 1.0, `*_fast_release_mult` 1.0,
`*_slow_attack_mult` 4.0, `*_slow_release_mult` 4.0 for each of
`low_`, `mid_`, `high_`.

IDs follow `{band}_{fast|slow}_{attack|release}_mult` (e.g. `low_fast_attack_mult`,
`high_slow_release_mult`). Exposed in the **ENVELOPE SHAPING** accordion as one column per
band (`LOW BAND` / `MID BAND` / `HIGH BAND`), four rows each: Fast Atk, Fast Rel, Slow Atk,
Slow Rel (closes U-4; [[ADR-0014 Global Envelope Shaping]]).

## Global envelope shaping (3 float) - see ADR-0014

| ID | Label | Default | Range | Smoothing | Unit |
|---|---|---|---|---|---|
| `env_time_scale` | Env Time Scale | 1.0 | 0.25-4.0, skew 0.5 | none (block snapshot) | x |
| `env_slow_scale` | Env Slow Scale | 1.0 | 0.5-4.0, skew 0.5 | none (block snapshot) | x |
| `env_curve` | Env Curve | 0.0 | 0.0-1.0, linear | none (block snapshot) | - |

`env_time_scale` multiplies all four follower times per band, `env_slow_scale` only the slow
attack/release times, and `env_curve` blends the follower law between exponential (`0.0`,
bit-identical legacy) and linear slew (`1.0`). No smoother is declared on these three:
`process()` reads `.value()` once per block and never steps a smoother (block-quantised).
`env_times` (`src/dsp/chain.rs`) preserves the legacy multiplication order per product with
the global scales appended last.

**Extreme stacks are not capped** beyond the follower floors (`attack ≥ 0.01 ms`,
`release ≥ 1.0 ms`): e.g. `release_time` 500 ms × slow multiplier 10 × `env_slow_scale` 4 ×
`env_time_scale` 4 gives an 80 s slow-release time (the default 50 ms slow release with
scale 4 × 4 is already 3.2 s). Either reduce the controls or keep extreme combinations out
of live sessions; a single time now needs no automation arithmetic, but nothing rejects
large products.

## Stereo detection (2) - see ADR-0015

| ID | Label | Type | Default | Range / options | Smoothing | Unit |
|---|---|---|---|---|---|---|
| `stereo_mode` | Stereo Mode | `IntParam` | 0 | 0 Independent / 1 Linked / 2 Mid/Side | none (block snapshot) | - |
| `stereo_link` | Stereo Link | `FloatParam` | 0.0 | 0.0-100.0, linear, 2 dp | none (block snapshot) | % |

`stereo_mode` selects independent (original per-channel path, bit-exact default), linked
(shared mid detection, audio stays L/R) or mid/side (M/S encode into the two channel
processors, decode before the finalizer). `stereo_link` blends own and mid envelopes in
linked mode only (`env = (1 - link) * own + link * mid`); it has no effect in independent or
mid/side. Both are snapshotted once per block; `src/snapshot.rs` clamps the mode to `0..=2`
before converting to the `u8` DSP contract and divides `stereo_link` by 100 into `0..=1`
(the DSP also sanitizes unknown modes to 0 and non-finite/out-of-range links). Exposed in
the **ADVANCED** accordion row 3 as a `STEREO DETECTION` segmented selector plus a `Link`
slider that is dimmed and pointer-disabled unless Linked is selected
([[ADR-0015 Stereo Detection Modes]]).

## Oversampling (1) - see ADR-0016

| ID | Label | Type | Default | Range / options | Smoothing | Unit |
|---|---|---|---|---|---|---|
| `oversample` | Oversample | `IntParam` | 0 | 0 Off / 1 2x / 2 4x | none (block snapshot) | - |

`oversample` is snapshotted once per block into `ProcessingValues.oversample: u8`
(unknown values fall back to Off in DSP). The factor is resolved against the host rate:
2x/4x are used when `fs × factor ≤ 768 kHz`; otherwise it falls back to the next lower
factor (4x → 2x → off). Latency is 0 off, **32 host samples at 2x**, **40 at 4x**; it is
reported through the host process context only when it changes (ADR-0016). The parameter is
**non-automatable** so DAWs do not automate a latency-changing control mid-stream. Exposed
in the **ADVANCED** accordion row 4 as an `OFF` / `2X` / `4X` `segmented` selector plus
`Latency: N samples` (resolved using the shared host sample rate).

## Output (3 float)

| ID | Default | Range | Smoothing | Unit |
|---|---|---|---|---|
| `input_gain` | 0.0 | −24…+24 dB | Linear 5 ms | dB |
| `output_gain` | 0.0 | −24…+24 dB | Linear 5 ms | dB |
| `mix` | 100.0 | 0–100 % | Linear 20 ms | % |

**GAIN M (2026-12-18):** `input_gain` and `output_gain` share `GAIN_MIN_DB = -24.0` /
`GAIN_MAX_DB = 24.0`; exact minimum maps to linear `0.0` (true mute), formats as `-inf`,
and its parser accepts `-inf`, `-infinity`, `mute`, `off` case-insensitively (with optional
`dB` unit). Other values keep one-decimal text and numeric parsing. In `SpectralProcessor`
both gains use a shared per-sample `GainRamp`: 10 ms linear (`ceil(0.01 * sr)` samples),
snap on activation/reset and exact-target snap at the end; unchanged targets are
bit-identical. No new parameter or GUI control was added
([[ADR-0011 Phase 0 DSP Correctness Hardening]]).

## Mode toggles (2 bool)

| ID | Default | Effect |
|---|---|---|
| `web_mode` | false | enables the per-band comb network ([[Web Mode Comb Filter]]) |
| `delta` | false | output becomes wet - dry ([[Audio Signal Flow]]) |

## Per-band audition routing (6 bool)

All default `false`; all-off reproduces the pre-routing output bit-for-bit
([[ADR-0010 Per-Band Solo and Bypass Routing]]).

| ID | Default | Effect |
|---|---|---|
| `low_solo` / `mid_solo` / `high_solo` | false | non-exclusive solo: any true makes only the soloed bands audible |
| `low_bypass` / `mid_bypass` / `high_bypass` | false | that band bypasses shaping and gain, passing the raw crossover band at unity |

Solo decides audibility, bypass selects content. Both are smoothed inside
`ChannelProcessor` (15 ms linear ramp, per sample), because the declared
`FloatParam` smoothers are never stepped by this plugin. The six flags are exposed
as **S / B chips** in each band-card header (`src/gui/widgets/toggles.rs::mini_toggle`).

## Web / comb controls (9 float)

| ID | Default | Range | Smoothing |
|---|---|---|---|
| `web_{low,mid,high}_delay` | 5.0 / 3.0 / 1.5 | 0.1–50 ms, skew 0.25 | Log 5 ms |
| `web_{low,mid,high}_feedback` | 0.5 | −0.95…+0.95 | Linear 5 ms |
| `web_{low,mid,high}_mix` | 50.0 | 0–100 % | Linear 20 ms |

(High band defaults to the shortest delay — 1.5 ms — low the longest — 5.0 ms.)

## Expert stage toggles (2 bool)

| ID | Default | Effect |
|---|---|---|
| `safety_clip` | false | master enable for the safety clip stage after output gain (hard ±1 fs by default; soft curve when `clip_soft` is on) |
| `dc_blocker` | false | ~20 Hz one-pole DC blocker before the crossover |

## Safety clip curve (4) — read only while `safety_clip` is on

| ID | Label | Default | Range | Smoothing | Unit |
|---|---|---|---|---|---|
| `clip_soft` | Soft Clip | false (bool) | off / on | raw flag | — |
| `clip_threshold` | Clip Threshold | 0.0 | −36…0 dBFS | Linear 5 ms | dB |
| `clip_knee` | Clip Knee | 0.0 | 0…12 dB | Linear 5 ms | dB |
| `clip_ceiling` | Clip Ceiling | 0.0 | −36…0 dBFS | Linear 5 ms | dB |

The three dB fields use `clip_db_param` (`value_formatter(1)`), matching host text
round-trip. With `clip_soft` off, or `clip_knee == 0`, the stage is the original hard
`clamp(-1, 1)` at defaults. `src/snapshot.rs` converts the dB values to a `ClipParams`
snapshot once per block ([[ADR-0013 Soft Clip Limiter Stage]]).

## Consumption rules (verified in `src/snapshot.rs` / `src/dsp/chain.rs`)

- `process()` calls `snapshot::read`, which rebuilds the whole `ProcessingValues` snapshot **every block** from atomic
  reads — no parameter is read per-sample from the atomics. The per-band parameters
  (attack/sustain/gain, four envelope multipliers, comb delay/feedback/mix) are grouped
  into `bands: [BandValues; 3]` (`src/dsp/band.rs`).
- `env_time_scale`, `env_slow_scale` and `env_curve` are snapshotted once per block and
  passed through `prepare_block` -> `ChannelProcessor::apply_block` -> `BandState::apply_block`.
  `env_times` combines base times, multipliers and scales; `TransientProcessor::set_curve`
  forwards the curve to both `EnvelopeFollower`s. At `1.0 / 1.0 / 0.0` the four products
  are bit-identical to the old per-band math.
- `stereo_mode` and `stereo_link` are snapshotted once per block into `u8` / `f32` fields
  (no smoothers; mode/link changes are block-quantised). The shared `LinkedDetector` is
  preallocated in `SpectralProcessor::new()`, configured for the coming block in
  `prepare_block`, updated on sample-rate changes and reset with the processor.
- Gains/mix are converted to linear domain at snapshot time (`10^(dB/20)`, `% / 100`);
  the exact `-24 dB` minimum for In/Out maps to `0.0` (true mute).
- `oversample` is resolved in `SpectralProcessor::prepare_block`: a factor change
  reconfigures every rate-dependent block at `fs × factor` and clears DSP history without
  allocating (comb capacity was reserved in `new()` / `activate()`); off path is direct.
- Bool flags are read raw (they switch stages that are then applied per sample). The
  solo/bypass flags are snapshotted per block and then ramped per sample in
  `ChannelProcessor`; Web mode uses a 10 ms fade in `ChannelProcessor`; In/Out gain changes
  use the shared 10 ms `GainRamp` in `SpectralProcessor`. The four `clip_*` values are
  converted to linear form (`ClipParams::from_db`) at snapshot time; the per-sample curve
  is memoryless and receives the already-finite post-gain sample.
- The GUI never writes parameters directly: widgets go through
  `ParamSetter::begin_set_parameter` / `set_parameter` / `end_set_parameter`
  (host stays in the loop for automation/undo) — see [[Theme and Widgets]].

## Per-band grouping

The declarations stay flat. `SpectralOrgasmParams::bands()` returns borrowed `BandParams` for
low, mid and high; `snapshot::read`, the band cards, ENVELOPE SHAPING and WEB MODE CONTROLS all
use it, so a new per-band parameter is added to that one list
([[ADR-0021 Band Parameter View]]).

## Preset serialization

Preset code walks the parameter list, so every one of the 60 IDs is written into JSON presets (`Preset::from_params`) and applied
back by ID (`Preset::apply`). `stereo_mode` and `oversample` are stored as JSON integers
(`ParamValue::Int`) and `stereo_link` as a float (integer-coded floats are also accepted).
Under P1 (2026-12-18), `apply` first restores every declared factory default and then
overlays typed keys present in the preset - so omitted keys never retain stale host values
and `PRESET_VERSION` stays 1. Old 41-key v1 presets restore the solo/bypass, `clip_*`,
`env_*`, stereo and `oversample` defaults (`stereo_mode` 0 Independent / `stereo_link` 0.0 /
`oversample` 0 Off). The built-in **"Clean"**
preset is generated from a fresh `SpectralOrgasmParams::default()` - so defaults documented
here are what "Clean" restores.

## Related

[[Audio Signal Flow]] (how values are consumed) · [[Feature Inventory]] (user-facing view) ·
[[GUI Architecture]] (which widget drives which parameter)
