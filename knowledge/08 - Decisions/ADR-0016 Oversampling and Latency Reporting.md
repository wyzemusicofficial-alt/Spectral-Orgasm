---
title: ADR-0016 Oversampling and Latency Reporting
type: adr
status: accepted
date: 2026-12-22
supersedes: []
verification: verified
verified_on: 2026-12-22
sources: [src/params.rs, src/lib.rs, src/dsp/oversample.rs, src/dsp/chain.rs, src/dsp/combfilter.rs, src/dsp/band.rs, src/presets/format.rs, src/gui/mod.rs, vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs, tests/dsp_oversampling.rs, tests/rt_alloc.rs, tests/robustness.rs, benches/dsp_benchmarks.rs, docs/oversampling_measurement.md]
---

# ADR-0016: Oversampling and Latency Reporting

## Context

Proposal 04 adds an optional oversampled per-channel chain. The measurement-first
gate (`docs/oversampling_measurement.md`) had to pass before shipping complexity:
with a corrected non-harmonic probe (6.173 kHz at −1 dBFS RMS; the proposal's
literal 6.3 kHz is 44.1/7 and folds aliases onto harmonics) the final chain
passes at **≥ 15.6 dB at 2×** and **≥ 26 dB at 4×** non-harmonic-energy
improvement in both the safety-clip and Web scenarios.

Constraints: one additive parameter, default off bit-identical and zero latency;
no new dependency; fixed allocation-free `process()`; ±2.0 output ceiling on
every path; latency must be host-visible and change when the factor changes.

## Decision

- **Parameter:** `oversample: IntParam` (0 Off / 1 2x / 2 4x, default 0),
  `#[id = "oversample"]`, **non-automatable** (`.non_automatable()`): a factor
  change alters latency and needs a host restart; unknown values fall back to
  off in the DSP. Count 56 → **57 = 44 `FloatParam` + 11 `BoolParam` +
  2 `IntParam`**. No smoother (`prepare_block` snapshots it as `u8`).
- **Module:** `src/dsp/oversample.rs` — a deep, fixed-state `Oversampler`
  (two channels) wrapping two cascaded linear-phase half-band FIR stages:
  65 taps (stage A, 2×) and 33 taps (stage B, 4×), Kaiser-windowed sinc with
  exact zero even taps, center tap 0.5 and unity DC gain. Polyphase ring
  buffers are inline arrays; no allocation, dynamic dispatch or locks.
  The half-band interpolation has a 2× gain so zero-stuffing preserves level.
- **Placement:** `SpectralProcessor::process_stereo_sample` /
  `process_mono_sample` upsample the host input, run the **whole existing
  chain** (input gain, DC blocker, crossover, shapers, Web combs, routing,
  Mix/Delta, output gain, finite guard, Safety Clip, ceiling) at
  `fs × factor` by calling the unchanged internal path, then down-sample.
  Stereo modes (independent/linked/mid-side) work unchanged on the internal
  samples; mono uses channel 0 of the resampler. When off, the original path
  is called directly — bit-identical, no resampler work or state touched.
- **Rate reconfigure:** `prepare_block` resolves the factor against the host
  rate; a factor change reconfigures all sample-rate-dependent blocks
  (crossovers, followers, combs, routing/Web steps, DC coefficient, gain
  ramps) at the internal rate and clears DSP histories. Gain ramps and fades
  are configured in internal-rate samples so their wall-clock time is
  preserved. Comb capacity is reserved for
  `ceil(0.05 × max_internal_rate)` samples in `new()` / `activate()` (not in
  `process()`); `CombFilter` now owns a per-instance buffer length and
  fallible `ensure_capacity_for_rate`. `SpectralProcessor::update_sample_rate`
  returns `false` if the reservation fails, and `activate` propagates it.
- **Rate cap:** internal rate ≤ **768 kHz**. 4× is allowed up to a 192 kHz
  host, 2× up to 384 kHz; higher requests fall back to the next lower factor
  (off above 384 kHz for 2×). This bounds comb memory (~450 KiB/channel at
  192 kHz/4×) and keeps all coefficients valid.
- **Latency:** **32 host samples at 2×**, **40 at 4×**, 0 off (verified by an
  impulse test relative to the neutral chain's fixed 1-sample all-pass peak).
  `SpectralOrgasm::process` calls `ProcessContext::set_latency_samples` only
  when the value changes; the editor shows the resolved latency beside the
  selector (`Latency: N samples`).
- **Ceiling deviation:** the internal finalizer uses a **1.8 ceiling** only
  while oversampling; the host-ceiling helper still enforces the documented
  **±2.0** after decimation. Without this, the linear-phase FIR's ~9 % Gibbs
  overshoot on a hard-limited waveform forces a host-rate ±2 clamp that
  re-introduces aliasing (measured: web gate dropped from 14–25 dB to
  ~5.7–6.7 dB). Off path keeps the exact ±2.0 clamp and is bit-identical.
- **Presets/state:** `add_int!("oversample", …)` / `apply_int!`; JSON writes an
  integer; `PRESET_VERSION` stays 1 and P1 restores 0 when the key is absent.
  New JSON round-trip test and fixture absence/default assertion.
- **GUI:** reused `segmented` widget: Advanced body 90 → 124 px with row 4
  `OVERSAMPLING` (`OFF` / `2X` / `4X`) + latency readout, leaving rows 1–3
  unchanged.
- **Vendor patch (third, documented in `vendor/nice-plug-0.3.0/PATCHES.md`):**
  the CLAP wrapper's `Task::LatencyChanged` called `host_latency.changed()`
  immediately when the plugin was deactivated; clap-validator rejects that
  ("Must only be called within `clap_plugin::activate`") in three parameter
  tests. The wrapper now records `latency_changed` and emits the callback from
  the next `activate()` (same path already used after a restart). This is a
  framework defect not reachable from plugin code; no dependency version bump.

## Consequences

- Off defaults are bit-identical: all 1080 pre-Phase-10 golden hashes unchanged;
  two new configs (`oversample_2x`, `oversample_4x`) add 80 cases (1160 total)
  in a separate commit.
- Real-time safety: `Oversampler` state is fixed-size inline; factor changes
  only recompute coefficients and reset state; comb capacity was preallocated.
  `tests/rt_alloc.rs` adds a fourth test sweeping 0/1/2/invalid 3 while toggling
  modes/flags/Web and mixing mono/stereo: zero allocations.
- Robustness matrices run all three factors across stereo modes, clip, Web,
  Delta, DC blocker and mono/stereo; outputs stay finite and within ±2.0.
- CPU is optional and off by default. Measured 2.24× / 4.42× baseline
  (`301.47` → `674.27` / `1331.03 ns`), ~6–8 % above the proposal's ratio
  estimate; see `docs/oversampling_measurement.md` and [[Benchmarks]].
- Linear-phase resampling has pre-ringing (noted risk in proposal); audition in
  a DAW remains an owner check in `MANUAL_TESTS.md`. Factor changes are
  block-quantised and request a host restart; interactive host behaviour is
  **UNVERIFIED** in this environment.

## Alternatives considered

- Reporting latency only from `activate()` — rejected: a runtime factor change
  would misalign host PDC until the next activation. Reporting from `process()`
  is the dynamic path; the vendor wrapper fix makes it CLAP-compliant.
- Host-rate hard clamp only with internal ±2.0 — rejected: aliasing from the
  clamp fails the measured gate in the Web scenario.
- No post-decimation clamp — rejected: violates the ±2.0 guarantee on hostile
  inputs (measured 2.68).
- Lowering the internal ceiling further to the worst-case FIR L1 bound
  (~1.18) — rejected: audible early clipping for hot signals; 1.8 plus host
  clamp covers typical reconstruction while keeping the guarantee.
- `EnumParam` — rejected for consistency with `stereo_mode` (`IntParam`, plain
  JSON integer, plain `u8` in `ProcessingValues`).
- New resampling crate — not needed; fixed Kaiser half-band tables fit the
  no-new-dependency constraint.

## Related

[[ADR Index]] · [[Audio Signal Flow]] · [[Parameter Architecture]] ·
[[Threading and Real-Time Safety]] · [[UI Overview]] · [[Preset System]] ·
[[Benchmarks]] · `docs/proposals/04-oversampling.md` ·
`docs/oversampling_measurement.md`
