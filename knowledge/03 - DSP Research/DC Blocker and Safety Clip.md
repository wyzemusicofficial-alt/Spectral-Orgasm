---
title: DC Blocker and Safety Clip
role: dsp
verification: verified
verified_on: 2026-12-18
sources: [src/dsp/chain.rs, src/gui/mod.rs, src/params.rs]
---

# DC Blocker and Safety Clip

**Code:** both live in `src/dsp/chain.rs` (`ChannelProcessor::process`,
`SpectralProcessor::process_stereo_sample` / `process_mono_sample`).
**Status:** verified against source 2026-12-18.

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

**Placement: output side**, after output gain:

```
if safety_clip { out = clamp(out, −1.0, +1.0) }
```

Hard `f32::clamp` — **hard clip**, no oversampling, no soft knee. Intended as a
"guarantee the signal stays within ±1 fs" toggle after the output gain stage.

## Always-on final ceiling

```
out = clamp(out, −2.0, 2.0)     ← unconditional, last operation per sample (stereo & mono)
```

Even with Safety Clip off, output can never exceed ±2.0 fs — a last-resort guard against
pathological parameter stacks (e.g. +24 dB in + +24 dB band gains + Web feedback).
This clamp is **always active** and cannot be disabled.

## Interaction summary (verified order)

```
input × input_gain ramp (D6) → [DC Blocker] → crossover (D5 all-pass)
→ shapers/gains/[Web]/audition routing → Mix or Delta vs raw band sum (D4)
→ × output_gain ramp → [Safety Clip ±1?] → [non-finite → 0] → final ±2 clamp → host
```

- `delta` mode output (wet − ordered raw band sum) passes through the same
  output-gain/clip/clamp stages.
- The ±2 clamp means +6 dB over full scale is the absolute maximum the plugin will emit;
  inter-sample peaks above that (after DAW resampling) are possible — unmeasured
  (experiment candidate, [[DSP Experiment]]).

## Related

[[Audio Signal Flow]] · [[Parameter Architecture]] (the two bool params) ·
[[Feature Inventory]] · [[Known Bugs and Technical Debt]]
