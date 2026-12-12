---
title: Envelope Follower
role: dsp
verification: verified
verified_on: 2026-11-10
sources: [src/dsp/transientshaper.rs]
---

# Envelope Follower

**Code:** `EnvelopeFollower` in `src/dsp/transientshaper.rs`.
**Status:** verified against source 2026-11-10.

The detection primitive under the transient shaper: a one-pole peak follower with
**independent attack and release time constants**.

## Math (verified)

Coefficient derivation (`update_coeffs`):

```
attack_samples  = max(attack_time_ms × 0.001 × fs, 1.0)
release_samples = max(release_time_ms × 0.001 × fs, 1.0)
attack_coeff  = exp(−1 / attack_samples)
release_coeff = exp(−1 / release_samples)
```

Per sample (`process`):

```
x = |input|
coeff = (x > envelope) ? attack_coeff : release_coeff      ← rise = fast path, fall = release
envelope = x + coeff × (envelope − x)                      ← standard one-pole smoothing
envelope = clamp(envelope, 0.0, 10.0)                      ← safety ceiling
return envelope
```

i.e. classic `env = (1−a)·x + a·env` with `a` selected by whether the signal is rising
above or falling below the current envelope — a **peak** (not RMS) follower.

## Verified behaviour & invariants

- Time constants are defined **in samples of 1-pole decay per sample**, so the effective
  −63 % time equals the requested ms at the current sample rate; coefficients are
  recomputed when times change > 0.001 ms or sample rate > 0.1 Hz.
- Minimums enforced in `set_times`: attack ≥ 0.01 ms, release ≥ 1.0 ms; constructor path
  uses `.max(1.0)` samples so no `exp(0)`/`exp(−inf)` degenerate coefficients.
- `envelope` starts at 0; `reset()` zeroes it.
- The clamp to 10.0 means extremely hot input (> ~20 dBFS sustained) saturates the
  envelope — subsequent `diff` math still works but ratios shrink (defensive design).
- Abs input ⇒ **unipolar peak** detection; DC bias or very low-frequency content keeps
  the envelope high (no high-pass before detection — documented trait, not a bug).

## Consumers (verified)

- `TransientProcessor` owns **two** followers (fast + slow) fed with the same band signal.
  The `fast − slow` difference is the transient indicator (see [[Transient Shaper]]).
- Nothing else in the crate uses `EnvelopeFollower` directly.

## Historical note

`TransientProcessor::set_times(attack, release)` is a **legacy convenience** kept for
backward compatibility (scales slow envelope to 4× fast: `attack×4` floored at 5 ms,
`release×4` floored at 20 ms). The active path uses `set_envelope_times()` with the four
per-band values from `prepare_block`. The benchmark harness still calls `set_times`
(`benches/dsp_benchmarks.rs`) — harmless but means benches use the legacy scaling.

## Related

[[Transient Shaper]] · [[Parameter Architecture]] (multiplier params) ·
[[Audio Signal Flow]]
