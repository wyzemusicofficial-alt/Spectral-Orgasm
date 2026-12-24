---
title: Envelope Follower
role: dsp
verification: verified
verified_on: 2026-12-21
sources: [src/dsp/transientshaper.rs]
---

# Envelope Follower

**Code:** `EnvelopeFollower` in `src/dsp/transientshaper.rs`.
**Status:** verified against source 2026-12-21.

The detection primitive under the transient shaper: a one-pole peak follower with
**independent attack and release time constants**.

## Math (verified)

Coefficient derivation (`update_coeffs`):

```
attack_samples  = max(attack_time_ms × 0.001 × fs, 1.0)
release_samples = max(release_time_ms × 0.001 × fs, 1.0)
attack_coeff  = exp(−1 / attack_samples)
release_coeff = exp(−1 / release_samples)
// Effective pole coefficients derived in update_coeffs / set_curve, once per block:
attack_eff  = curve == 0 ? attack_coeff
    : attack_coeff  + curve × ((1 − 1 / attack_samples)  − attack_coeff)
release_eff = curve == 0 ? release_coeff
    : release_coeff + curve × ((1 − 1 / release_samples) − release_coeff)
```

Per sample (`process`, branch-free — identical work to the historical follower):

```
x = |input| (non-finite input → 0)
coeff = (x > envelope) ? attack_eff : release_eff      ← rise = fast path, fall = release
envelope = x + coeff × (envelope − x)                  ← one-pole smoothing
envelope = clamp(envelope, 0.0, 10.0)                  ← safety ceiling
return envelope
```

i.e. classic `env = (1−a)·x + a·env` with `a` selected by whether the signal is rising
above or falling below the current envelope — a **peak** (not RMS) follower. At
`curve == 0.0` the effective coefficients are copied from the raw exponential
coefficients bit-for-bit, so the default is bit-identical. For `curve > 0` the step
`1 − a` is blended from the exponential `1 − coeff` toward the linear-slew `1 / N`
(`N = max(ms × 0.001 × fs, 1)`), i.e. `a` moves from `coeff` toward `1 − 1 / N`; at
`curve = 1.0` the envelope advances linearly toward the target in `N` samples.
Intermediate values blend the two laws. The curve is a shape/character control, not a
time control.

## Verified behaviour & invariants

- Time constants are defined **in samples of 1-pole decay per sample**, so the effective
  -63 % time equals the requested ms at the current sample rate; coefficients are
  recomputed when times change > 0.001 ms or sample rate > 0.1 Hz.
- `set_curve(curve)` clamps to `0..1` (non-finite → `0.0`) and recomputes the effective
  pole coefficients once; `curve == 0.0` copies the raw exponential coefficients
  bit-for-bit, while `curve > 0` shifts the step toward the linear-slew law (a
  shape/character control, not a timing control). The per-sample `process` is branch-free
  and reads only `attack_eff`/`release_eff` ([[ADR-0014 Global Envelope Shaping]]).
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
