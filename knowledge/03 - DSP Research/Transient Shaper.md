---
title: Transient Shaper
role: dsp
verification: verified
verified_on: 2026-12-20
sources: [src/dsp/transientshaper.rs, src/dsp/chain.rs, src/dsp/band.rs, benches/dsp_benchmarks.rs]
---

# Transient Shaper

**Code:** `src/dsp/transientshaper.rs` (`TransientProcessor`, `EnvelopeFollower`).
**Status:** verified against source 2026-12-20.

The core effect of the plugin: per-band separation of *transient* (attack) content from
*sustain* content using two envelope followers at different speeds, then applying
independent dB gains to each portion.

## Structure (verified)

One `TransientProcessor` per band per channel (6 instances total):

```
band input ──┬──► fast_envelope (EnvelopeFollower) ──┐
             └──► slow_envelope (EnvelopeFollower) ──┴──► ratio math ──► gain ──► output
```

Base envelope times (constructed in `BandState::new`, `src/dsp/band.rs`, called from
`ChannelProcessor::new`):
fast = 5 ms attack / 50 ms release; slow = 20 ms / 200 ms (comment: "legacy defaults …
slow = 4× fast"). At runtime the times come from parameters:
`BandState::apply_block` sets `fast = base_attack × band.fast_attack_mult`,
`slow = base_attack × band.slow_attack_mult` (and the release equivalents) in the same
f32 multiplication order as before (see [[Parameter Architecture]]).

## Algorithm (verified, `process()`)

1. **Silence fast-path:** if `|input| < 1e-10`, both envelopes are ticked with `0.0`
   (so they keep decaying) and the input passes through **unshaped**. Code comment:
   "Keep envelopes decaying during silence so the first transient after silence is correct."
2. `fast_env = fast_envelope.process(input)`, `slow_env = slow_envelope.process(input)`.
3. `diff = max(fast_env − slow_env, 0)` — only *leading* differences count as transient.
4. `transient_ratio = clamp(diff / max(fast_env, 1e-6), 0, 1)`; `sustain_ratio = 1 − transient_ratio`.
5. Linear gains: `attack_gain = 10^(attack_dB/20)`, `sustain_gain = 10^(sustain_dB/20)`.
   Since 2026-11-10 these are **cached** on the processor (`cached_attack_db` /
   `attack_gain`, same for sustain): the per-sample path compares the incoming dB value
   against the cache and only recomputes `powf` when it changes (block-stable params ⇒
   normally zero conversions per sample). Same math, output-identical.
6. Crossfade-style factors:
   `transient_gain_factor = 1 + (attack_gain − 1)·transient_ratio`
   `sustain_gain_factor  = 1 + (sustain_gain − 1)·sustain_ratio`
   `total_gain = clamp(transient_gain_factor × sustain_gain_factor, 0.06, 16.0)`
   (≈ −24…+24 dB combined range — comment: "allow full ±24 dB range … a bit extended").
7. `output = input × total_gain`; non-finite → 0.0; final safety clamp ±10.

Interpretation (derived from the math above): at `transient_ratio = 1` (pure transient)
only the Attack knob acts; at `transient_ratio = 0` (pure sustain) only the Sustain knob
acts. Intermediate content blends both factors.

## Default behaviour with defaults

With Attack = Sustain = 0 dB both gains are 1.0 → `total_gain = 1.0` → **transparent**.
Positive Attack boosts only moments where fast > slow (hits, plucks); Sustain ≥ 0 lifts
the body between hits.

## Safety / robustness (verified)

- Envelope state clamped to `[0, 10]` inside `EnvelopeFollower::process`.
- `set_times` enforces minimums: attack ≥ 0.01 ms (via `max(0.01)`), release ≥ 1.0 ms;
  skips recompute when the change ≤ 0.001 ms.
- Output finite-check + ±10 clamp (defensive; feeding `f32::NAN` params can't propagate).
- Silence gate threshold 1e-10.

## Tests & benchmarks (verified in code)

- `test_envelope_follower`: impulse rises into `(0, 1]`, then decays.
- `test_transient_processor`: silence returns 0; `process(1.0, 6.0, 0.0)` stays ≥ 0.9.
- Criterion: `transient_shaper_process_sample` (input 0.5, attack 6 dB, sustain −3 dB);
  `full_processing_chain` runs crossover + three shapers (see [[Benchmarks]]).
- Measured 2026-11-10 (corrected, `black_box` dB args): **9.81 ns/sample** with stable
  params (cache hit) vs **31.84 ns** when the dB value changes every call (cache miss,
  two `powf`) — see [[Benchmarks]].

## Open questions (proposal/unverified — see [[DSP Research Index]])

- No listening/measurement data on how the `diff/fast` ratio behaves for dense material
  (sustained pads → ratio ~0, so Attack does nothing — is that desired on full mixes?).
- The 0.06..16 clamp means extreme Attack+Sustain stacks interact non-linearly
  (product of factors, not sum) — behaviour at the extremes unmeasured.
- Per-band multiplier rationale (low band = "slower detection") is a code comment only.

## Related

[[Envelope Follower]] (the detection primitive) · [[Audio Signal Flow]] (placement) ·
[[Three-Band Crossover]] (what feeds it)
