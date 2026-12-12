---
title: ADR-0006 Preallocated Comb Delay Buffers
type: adr
status: superseded
date: inferred
superseded_by: ADR-0008
verification: verified
verified_on: 2026-11-10
sources: [src/dsp/combfilter.rs, src/dsp/chain.rs, src/params.rs]
---

# ADR-0006: Fixed-capacity comb buffers with integer delay (no interpolation)

> **Superseded 2026-12-12 by [[ADR-0008 Interpolated Smoothed Comb Delay]].**
> The fixed-preallocation principle survives; the 10 000-sample capacity, the integer-only
> delay and the "no interpolation" choice do not. Kept for history.

## Context

Web mode adds feedback comb filters to the audio path — they must satisfy the project's
allocation-free RT rule while supporting 0.1–50 ms delays across sample rates up to
192 kHz, with live-adjustable delay time.

## Decision (verified in code)

- Each `CombFilter` owns a **fixed `Vec<f32>` of `MAX_DELAY_SAMPLES = 10_000`**,
  allocated once in `new()` (comment: 50 ms @ 192 kHz = 9600 + headroom; covers
  44.1/48/88.2/96 kHz). Never resized; `reset()` fills with zeros.
- Delay is an **integer sample count** (`delay_samples`), recomputed from ms on
  `set_delay_ms` (clamped 0.1–50 ms → `samples.clamp(1, MAX−1)`); `update_sample_rate`
  preserves the ms value, not the count.
- Read position via wraparound subtraction (no fractional addressing, no interpolation
  of the delay line).
- Feedback clamped ±0.95, output ±10 with non-finite fallback; params pushed every block
  in `prepare_block` so toggling Web on is instant.

## Consequences

- ✅ Zero allocation on the RT path by construction (capacity fixed at construction).
- ✅ Bounded worst-case cost: constant-time indexed read/write regardless of settings;
  10 000×4 B × 6 instances = 240 KB per plugin instance (memory cost is deliberate).
- ⚠️ **Delay changes jump discontinuously** (integer offset shift, no crossfade) —
  moving the Delay slider live may click; audibility unmeasured (tech-debt #2,
  experiment candidate in [[DSP Research Index]]).
- ⚠️ No modulation/LFO read head → Web mode is static colouring only (a flanger-style
  sweeping read would need fractional delay + smoothing — future feature, not planned).
- ⚠️ At 44.1 kHz the 50 ms cap allows 2205 samples of the 10 000 buffer to ever be used;
  the buffer is sized for the highest supported rate, not the current one (waste is
  trivial and the alternative — per-rate allocation — is an RT hazard).

## Alternatives considered

- `Vec::resize` per delay change: rejected (RT allocation).
- Fractional delay + linear interpolation: smoother sweeps, more math per sample — not
  implemented; would be the natural upgrade if click measurements justify it.
- Bounded `ArrayVec`/fixed `[f32; N]`: equivalent semantics; current code chose `Vec`
  allocated at construction (still allocation-free during processing).

## Related

[[Web Mode Comb Filter]] · [[Threading and Real-Time Safety]] ·
[[Known Bugs and Technical Debt]] #2 · [[Audio Signal Flow]]
