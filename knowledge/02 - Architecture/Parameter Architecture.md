---
title: Parameter Architecture
role: architecture
verification: verified
verified_on: 2026-11-10
sources: [src/params.rs, src/lib.rs, src/presets.rs]
---

# Parameter Architecture

All host parameters of `SpectralOrgasmParams` (`src/params.rs`, `#[derive(Params)]`),
as verified 2026-11-10. **41 parameters total: 37 `FloatParam` + 4 `BoolParam`.**

Conventions (verified):
- **IDs** are snake_case strings (`#[id = "low_freq"]`) — stable identifiers used by host
  automation **and** as JSON keys in presets (`src/presets.rs`). Changing an ID breaks
  both existing sessions and saved presets.
- **Smoothers**: `SmoothingStyle::Linear(ms)` for dB/% values, `Logarithmic(ms)` for
  frequency/time/delay/mult values (strictly-positive ranges). The smoother value is what
  `process()` reads via `FloatParam::value()`.
- Helper builders at the bottom of `params.rs`: `db_param`, `delay_param`,
  `feedback_param`, `mix_percent_param`, `envelope_mult_param`.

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

## Envelope base times (2 float)

| ID | Default | Range | Smoothing | Unit |
|---|---|---|---|---|
| `attack_time` | 5.0 | 0.1–100, skew 0.25 | Log 5 ms | ms |
| `release_time` | 50.0 | 10–500, skew 0.25 | Log 5 ms | ms |

## Per-band envelope multipliers (12 float) — 0.1–10×, skew 0.5, Log 5 ms

Multiply the base times per band (`src/dsp/chain.rs::prepare_block`).
Defaults: `*_fast_attack_mult` 1.0, `*_fast_release_mult` 1.0,
`*_slow_attack_mult` 4.0, `*_slow_release_mult` 4.0 for each of
`low_`, `mid_`, `high_`.

IDs follow `{band}_{fast|slow}_{attack|release}_mult` (e.g. `low_fast_attack_mult`,
`high_slow_release_mult`). **Host-visible but not shown in the GUI** — reachable through
DAW automation/CC maps only.

## Output (3 float)

| ID | Default | Range | Smoothing | Unit |
|---|---|---|---|---|
| `input_gain` | 0.0 | −24…+24 dB | Linear 5 ms | dB |
| `output_gain` | 0.0 | −24…+24 dB | Linear 5 ms | dB |
| `mix` | 100.0 | 0–100 % | Linear 20 ms | % |

## Mode toggles (2 bool)

| ID | Default | Effect |
|---|---|---|
| `web_mode` | false | enables the per-band comb network ([[Web Mode Comb Filter]]) |
| `delta` | false | output becomes wet − dry ([[Audio Signal Flow]]) |

## Web / comb controls (9 float)

| ID | Default | Range | Smoothing |
|---|---|---|---|
| `web_{low,mid,high}_delay` | 5.0 / 3.0 / 1.5 | 0.1–50 ms, skew 0.25 | Log 5 ms |
| `web_{low,mid,high}_feedback` | 0.5 | −0.95…+0.95 | Linear 5 ms |
| `web_{low,mid,high}_mix` | 50.0 | 0–100 % | Linear 20 ms |

(High band defaults to the shortest delay — 1.5 ms — low the longest — 5.0 ms.)

## Expert toggles (2 bool)

| ID | Default | Effect |
|---|---|---|
| `safety_clip` | false | hard-clamp ±1 fs after output gain |
| `dc_blocker` | false | ~20 Hz one-pole DC blocker before the crossover |

## Consumption rules (verified in `src/lib.rs` / `src/dsp/chain.rs`)

- `process()` rebuilds the whole `ProcessingValues` snapshot **every block** from atomic
  reads — no parameter is read per-sample from the atomics.
- Gains/mix are converted to linear domain at snapshot time (`10^(dB/20)`, `% / 100`).
- Bool flags are read raw (they switch stages that are then applied per sample).
- The GUI never writes parameters directly: widgets go through
  `ParamSetter::begin_set_parameter` / `set_parameter` / `end_set_parameter`
  (host stays in the loop for automation/undo) — see [[Theme and Widgets]].

## Preset serialization

Every one of the 41 IDs is written into JSON presets (`Preset::from_params`) and applied
back by ID (`Preset::apply`). The built-in **"Clean"** preset is generated from a fresh
`SpectralOrgasmParams::default()` — so defaults documented here are what "Clean" restores.

## Related

[[Audio Signal Flow]] (how values are consumed) · [[Feature Inventory]] (user-facing view) ·
[[GUI Architecture]] (which widget drives which parameter)
