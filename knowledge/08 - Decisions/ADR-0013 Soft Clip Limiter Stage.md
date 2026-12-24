---
title: ADR-0013 Soft Clip Limiter Stage
type: adr
status: accepted
date: 2026-12-21
supersedes: []
verification: verified
verified_on: 2026-12-21
sources: [src/params.rs, src/lib.rs, src/dsp/chain.rs, src/presets/mod.rs, src/presets/format.rs, src/gui/mod.rs, src/gui/widgets/, tests/golden_dsp.rs, tests/robustness.rs, tests/rt_alloc.rs, benches/dsp_benchmarks.rs, docs/proposals/03-soft-clip-limiter.md]
---

# ADR-0013: Soft Clip Limiter Stage

## Context

The opt-in `safety_clip` bool applied one hard `clamp(-1.0, 1.0)` after output
gain and before the unconditional ±2.0 backstop (`src/dsp/chain.rs`). Hard
clipping folds every overshoot into a flat top (harmonic splatter, all-or-
nothing level management at 0 dBFS, no knee or lower ceiling). Proposal 03
asked for a configurable, memoryless soft-knee curve behind the existing
switch while keeping every existing parameter ID/range/default and the
default output bit-identical. Hard constraints: `process()` stays
allocation-free and lock-free, no per-sample `powf`/logs/tables, presets and
old sessions remain compatible, and the GUI keeps existing control positions
fixed.

## Decision

- Add four host parameters to `SpectralOrgasmParams` (`src/params.rs`), total
  **47 → 51 (40 `FloatParam` + 11 `BoolParam`)**:
  - `clip_soft` (`BoolParam`, default `false`) - soft curve on/off.
  - `clip_threshold` (`FloatParam`, −36…0 dBFS, default `0.0`).
  - `clip_knee` (`FloatParam`, 0…12 dB, default `0.0`).
  - `clip_ceiling` (`FloatParam`, −36…0 dBFS, default `0.0`).
  The three dB fields use `clip_db_param` (linear 5 ms smoothing,
  `value_formatter(1)`, unit `" dB"`).
- `process()` snapshots all four values once per block into
  `ProcessingValues.clip: ClipParams` via `ClipParams::from_db`:
  `t = 10^(threshold/20)`, `c = 10^(ceiling/20)`, `k = 10^(knee/20)`,
  `lo = min(t/k, c)`, `soft = clip_soft && knee_db > 0 && ceiling > lo`,
  `hard = min(t, c)`.
- `safety_clip` stays the master enable. With it off, `finalize_sample` never
  calls the curve pipeline, so output is unchanged bit-for-bit. With it on,
  `safety_clip_sample` (`src/dsp/chain.rs`, private `#[inline]`) branches:
  - hard: `clamp(x, -hard, hard)` (the original ±1 clamp at defaults);
  - soft: `a = |x|`; if `a <= lo` return `x` unchanged (preserves `-0.0`);
    otherwise `m = lo + (c - lo) * ((a - lo) / ((a - lo) + (c - lo)))`,
    signed with `copysign(m, x)`. `knee == 0` or `c <= lo` falls back to the
    hard branch bit-exactly.
  The call stays after Mix/Delta, output gain and `finite_or_zero`, and
  before the final ±2.0 clamp. The curve is memoryless (no state, attack/
  release, look-ahead or linked stereo), has no per-sample `powf`/logs/tables
  and allocates nothing.
- GUI (`advanced_body` in `src/gui/mod.rs`): the Advanced body grows 24 → 64
  px. Row 1 keeps SAFETY CLIP and DC BLOCKER at their original positions; row
  2 holds SOFT CLIP (`clip_soft`), Threshold, Knee and Ceiling sliders. All
  four row-2 controls are disabled, dimmed and non-interactive while
  `safety_clip` is off (`toggle_in` and `SliderConfig` gain an `enabled`
  flag).
- Presets: `Preset::from_params` writes the four new keys;
  `Preset::apply` still restores all 51 declared defaults then overlays keys
  present in the file (P1), so old/partial v1 presets get the clip defaults and
  the hard path. `PRESET_VERSION` remains 1; built-in Clean gains the four
  keys. `src/presets.rs` is split into `src/presets/{mod,format,manager}.rs`
  with the same crate-visible exports.

## Consequences

- Defaults and `safety_clip` off remain bit-identical; golden hashes
  (`tests/golden/hashes.golden`, 880 cases) are unchanged. Knee 0 or
  `ceiling <= lo` matches the hard clamp exactly (unit-tested via `to_bits()`).
- Soft knee entry is C1 (slope 1 at `lo`), monotonic, bounded by `ceiling`
  and never exceeds the input magnitude above `lo`; negative symmetry and
  `-0.0`/denormal pass-through are unit-tested. NaN/∞ still hit
  `finite_or_zero` before the comparator.
- Costs/risks: sample-peak limiting only (inter-sample overshoot allowed);
  aliasing is reduced in harmonic order but not removed; per-channel
  independent clipping can shift the stereo image on asymmetric material;
  the DC blocker is upstream. A linked stereo ceiling, look-ahead, true-peak
  and oversampling are deferred.
- Bench (`cargo bench`, 2026-12-21): `full_process_stereo_sample` 307.89 ns
  vs `full_process_stereo_sample_soft_clip` 301.98 ns - no measurable
  regression (criterion). Tests: **82 passed / 0 failed / 3 ignored**;
  robustness matrices run with soft clipping enabled and `tests/rt_alloc.rs`
  exercises the soft path with zero allocations.
- Runtime verification: preview harness checked at 100% and 150% scale
  (disabled/dim row 2 ignores clicks, enabling SAFETY CLIP brightens it, SOFT
  CLIP toggles, sliders move). The interactive FL Studio pass on this build
  remains **UNVERIFIED** (owner; see `MANUAL_TESTS.md`).

## Alternatives considered

- Always-on soft curve or soft by default - rejected: would change default
  sound, presets and golden renders before an owner listening decision;
  opt-in keeps bit-identity and is reversible via `clip_soft`.
- Three-way mode via `EnumParam`/`IntParam` - avoided: pinned nice-plug 0.3
  API is unexercised for those; `BoolParam` + knee 0 gives a bit-exact off/
  hard/soft story.
- Per-sample `powf`/`tanh`/lookup table - rejected: per-sample cost and
  rounding/table issues; only one division in the above-knee branch.
- Linked stereo / look-ahead / oversampled true-peak limiter - deferred:
  needs shared state or added latency and a behaviour change beyond the
  proposal.

## Related

[[ADR Index]] · [[Audio Signal Flow]] · [[Parameter Architecture]] ·
[[DC Blocker and Safety Clip]] · `docs/proposals/03-soft-clip-limiter.md`
