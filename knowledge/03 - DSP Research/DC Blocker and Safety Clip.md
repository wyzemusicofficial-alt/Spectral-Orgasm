---
title: DC Blocker and Safety Clip
role: dsp
verification: verified
verified_on: 2026-12-21
sources: [src/dsp/chain.rs, src/gui/mod.rs, src/params.rs]
---

# DC Blocker and Safety Clip

**Code:** both live in `src/dsp/chain.rs` (`ChannelProcessor::process`,
`SpectralProcessor::process_stereo_sample` / `process_mono_sample`; safety clip curve in
private `finalize_sample_at` → `safety_clip_sample`, host `finalize_oversampled`).
**Status:** verified against source 2026-12-22 (Phase 10 oversampling note below).

Two optional protection stages plus one always-on ceiling.

## DC Blocker (opt-in, `dc_blocker` bool, default off)

**Placement: input side** — applied to the post-gain signal (`input × input_gain`,
D1-sanitized to finite) and *before* the crossover split. It shapes both the wet bands
and the Mix/Delta raw-band reference (the reference is no longer the post-DC dry signal;
see [[ADR-0011 Phase 0 DSP Correctness Hardening]]). The GUI caption now reads
"DC blocker at input • safety clip at output."

Difference-equation one-pole high-pass (verified):

```
coeff  dc_coeff = 1 − (2π × 20 Hz / fs)        ← computed in update_sample_rate(); ~20 Hz cutoff
y[n] = x[n] − x[n−1] + coeff × y[n−1]
state per channel: dc_state = (x[n−1], y[n−1])   ← (f32, f32) in ChannelProcessor
denormal flush: |y| < 1e-20 → 0.0
```

Notes (verified):
- The `1 − 2π fc/fs` coefficient form is the standard **first-order** RC-style blocker
  approximation (valid well below Nyquist; cutoff softens at very high sample rates —
  behaviour at 192 kHz untested).
- State is cleared by `reset()` and starts at (0, 0). D1 checks the incoming value for
  non-finite and resets non-finite `(x1, y1)` state (plus band/crossover state) so bad
  samples recover to the zero-control trajectory; the GUI caption was corrected to
  "DC blocker at input • safety clip at output." during Tier A (A2).
- Input gain is ramped per sample by D6 (`GainRamp`, 10 ms linear; exact minimum = 0),
  so changes upstream of the DC blocker are click-free and minimum gives true silence
  (input mute leaves ~67 ms of crossover ring-down before exact zeros).

## Safety Clip (opt-in, `safety_clip` bool, default off)

**Placement: output side**, after output gain and the non-finite guard, before the final
±2.0 ceiling. `safety_clip` is the master enable; the curve is selected by `clip_soft`
([[ADR-0013 Soft Clip Limiter Stage]]).

```
if safety_clip:
    if clip.soft:                        // clip_soft && knee > 0 dB && ceiling > lo
        a = |out|
        if a <= lo: out unchanged
        else:       m = lo + (c − lo) × (a − lo) / ((a − lo) + (c − lo))
                    out = copysign(m, out)
    else:
        out = clamp(out, −hard, +hard)   // hard = min(t, c)
```

- **Hard path (default):** `clip_soft` false, or `clip_knee == 0`, or a ceiling at/under
  the knee start falls back bit-exactly to the original `clamp(-1.0, +1.0)` hard clip.
  No oversampling, no state.
- **Soft path:** memoryless soft-knee curve, C1 at `lo` (slope 1), monotonic, bounded by
  `ceiling`; below `lo` samples pass through bit-exactly (including `-0.0` and denormals).
  `lo = min(t/k, c)` with `t = 10^(threshold/20)`, `k = 10^(knee/20)`,
  `c = 10^(ceiling/20)` computed once per block in `ClipParams::from_db`. Only a compare
  plus one division per above-knee sample; no logs/tables/`powf` per sample.
- Parameters (`src/params.rs`, dB fields linear 5 ms smoothing): `clip_threshold`
  −36…0 dBFS default 0.0, `clip_knee` 0…12 dB default 0.0, `clip_ceiling` −36…0 dBFS
  default 0.0. In the GUI's Advanced panel the row-2 Soft Clip/Threshold/Knee/Ceiling
  controls are disabled and dimmed while `safety_clip` is off. Sample-peak limiting only
  (no true-peak/look-ahead/linked stereo).

## Always-on final ceiling

```
out = clamp(out, −2.0, 2.0)     ← unconditional, last operation per sample (stereo & mono)
```

Even with Safety Clip off, output can never exceed ±2.0 fs - a last-resort guard against
pathological parameter stacks (e.g. +24 dB in + +24 dB band gains + Web feedback).
This clamp is **always active** and cannot be disabled.

**Oversampling nuance (Phase 10, ADR-0016):** while oversampling is active the internal
finalizer uses a **1.8** ceiling (to leave room for the decimation FIR's ~9 % Gibbs
overshoot on hard-limited waveforms) and the host-rate `finalize_oversampled` helper
enforces finite **±2.0** after decimation. The off path keeps the exact ±2.0 clamp and
stays bit-identical. `finalize_sample_at(..., ceiling)` is the shared rule; the test helper
`finalize_sample` wraps it at 2.0.

## Interaction summary (verified order)

```
input × input_gain ramp (D6) → [DC Blocker] → crossover (D5 all-pass)
→ shapers/gains/[Web]/audition routing → Mix or Delta vs raw band sum (D4)
→ × output_gain ramp → non-finite → 0 → [Safety Clip curve] → final ±2 clamp → host
```

- `delta` mode output (wet − ordered raw band sum) passes through the same
  output-gain/clip/clamp stages.
- The ±2 clamp means +6 dB over full scale is the absolute maximum the plugin will emit;
  inter-sample peaks above that (after DAW resampling) are possible — unmeasured
  (experiment candidate, [[DSP Experiment]]).

## Related

[[Audio Signal Flow]] · [[Parameter Architecture]] (the clip params) ·
[[ADR-0013 Soft Clip Limiter Stage]] · [[ADR-0016 Oversampling and Latency Reporting]] ·
[[Feature Inventory]] · [[Known Bugs and Technical Debt]]
