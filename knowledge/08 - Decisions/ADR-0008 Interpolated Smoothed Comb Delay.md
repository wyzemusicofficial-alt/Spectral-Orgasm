---
title: ADR-0008 Interpolated Smoothed Comb Delay
type: adr
status: accepted
date: 2026-12-12
supersedes: [ADR-0006]
verification: verified
verified_on: 2026-12-12
sources: [src/dsp/combfilter.rs, src/dsp/chain.rs, tests/golden/hashes.golden]
---

# ADR-0008: Interpolated, smoothed comb delay with 384 kHz capacity

## Context

ADR-0006 sized every `CombFilter` at a fixed 10 000 samples (50 ms @ 192 kHz) and used an
integer sample delay with no interpolation. Two verified consequences:

- 50 ms at 384 kHz needs 19 200 samples, so the maximum delay silently collapsed above
  ~200 kHz (`MAX_DELAY_SAMPLES` clamp).
- `set_delay_ms` swapped the integer read offset immediately; a slider move stepped the
  read head and could click (audibility unmeasured, no DAW test available).

Both are in the B1 hardening scope; the RT constraints (allocation-free, lock-free,
panic-free) still apply.

## Decision

- Preallocate `BUFFER_LEN = 19_201` samples (`MAX_DELAY_SAMPLES = 19_200` = 50 ms @
  384 kHz + one interpolator guard slot) once in `new()`; never resize at runtime.
- Store delay as `f32` samples (`delay_target`, `delay_current`) and read the delay line
  with linear interpolation between the two neighbouring taps.
- Glide `delay_current` to `delay_target` per sample with a one-pole filter
  (`DELAY_SMOOTHING_MS = 20.0`, coefficient computed once per sample-rate change). The
  first value after construction/reset snaps (`primed` flag) to avoid a startup ramp.
- Wrap the read index with branches (as before), not `%`, to keep the per-sample cost
  predictable; the coefficient update is one multiply-add.
- `update_sample_rate` rescales both current and target from the stored sample counts so
  the delay **time** is preserved; non-finite/zero rates are ignored.

## Consequences

- ✅ Delay is continuous under automation; no integer read-head jumps.
- ✅ Full 0.1–50 ms range at every rate up to 384 kHz.
- ✅ RT-safe: fixed allocation at construction; no locks, no per-sample branches on
  parameter state beyond arithmetic; no `%`/division in `process()`.
- ⚠️ Memory grows to 12 × 19 201 × 4 B ≈ 900 KB per plugin instance (was ≈ 240 KB).
  Deliberate trade for 384 kHz support without runtime allocation.
- ⚠️ Interpolation is first-order: it adds a mild low-pass (≈ sinc² droop) to the delayed
  tap. At 50 ms the delay is a musical effect, not a measurement path; acceptable.
- ℹ️ All web-on golden hashes changed by design (2026-12-12); silence cases are unchanged.
  A 20 ms glide means the rendered delay differs from the old integer truncation even for
  a static 5 ms setting (5 ms @ 44.1 kHz = 220.5 samples).
- ℹ️ The smoothing is intentionally not a zipper-free crossfade of two read heads; a
  single gliding head is simpler and sufficient for a static colouring effect.

## Alternatives considered

- Keep 10 000 samples and reject rates > 192 kHz — rejected: the host can hand any rate.
- Allocate per-rate at `prepare()` — rejected: allocation on the audio thread.
- Power-of-two buffer + bitmask wrap — rejected: 32 768 samples costs ~1.5 MB per
  instance for no measured gain; branch wrap matches the existing pattern.
- Two-head crossfade on delay change — deferred: more state and CPU for an effect whose
  click audibility was never demonstrated.
- Sub-sample (all-pass) interpolation — deferred: linear interpolation is adequate for a
  comb colouring stage and cheaper per sample.

## Related

[[ADR Index]] · [[Web Mode Comb Filter]] · [[Threading and Real-Time Safety]] ·
[[Known Bugs and Technical Debt]]
