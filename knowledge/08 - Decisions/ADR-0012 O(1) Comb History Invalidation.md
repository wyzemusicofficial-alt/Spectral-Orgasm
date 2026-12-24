---
title: ADR-0012 O(1) Comb History Invalidation
type: adr
status: accepted
date: 2026-12-19
supersedes: []
verification: verified
verified_on: 2026-12-19
sources: [src/dsp/combfilter.rs, src/dsp/chain.rs, tests/dsp_correctness.rs, tests/golden/hashes.golden]
---

# ADR-0012: O(1) Comb History Invalidation

## Context

ADR-0011 (D2) stopped Web mode from replaying stale echoes by clearing all
three comb delay lines after the 10 ms Web fade-out settles. `CombFilter`
buffers are fixed at 19,201 `f32` samples (50 ms at 384 kHz); one
`ChannelProcessor` cleared three buffers and a stereo instance cleared six in
the same audio sample — 115,206 floats, about 0.44 MiB of memory writes inside
one callback (`src/dsp/combfilter.rs`, `src/dsp/chain.rs`).

The clear was allocation-free and bounded, but it was a worst-case burst on
the real-time thread. The no-replay behaviour itself is required: old history
from a previous Web session must not become audible again when Web is enabled
later.

## Decision

`CombFilter` owns a `valid_len: usize` count of the most-recent samples in the
delay line that hold valid history. Each read checks the tap distance against
`valid_len` and substitutes silence for taps beyond it. `invalidate_history()`
sets `valid_len = 0` in O(1); it does not zero the buffer. Subsequent writes
overwrite slots as the valid tail grows, and taps beyond the valid tail are
unreadable, so stale values can never be observed. `reset()` uses the same
invalidation, and `clear_buffer()` is removed. The Web-off path in
`ChannelProcessor` calls `invalidate_history()` for each comb instead of a
full-buffer fill.

## Consequences

- ✅ Web-off history invalidation costs O(1) instead of a ~0.44 MiB write burst
  per stereo channel pair on the audio thread.
- ✅ Delay reads stay branch-predictable and allocation-free; the golden
  reference and existing Web no-replay tests are unchanged.
- ✅ `CombFilter` keeps ownership of validity; callers only request
  invalidation and cannot read raw buffer contents.
- ⚠️ Buffer memory is not wiped. This is safe because every read is gated by
  `valid_len`; any future direct buffer access must preserve that invariant.
- ℹ️ Bit-identical to a freshly zero-filled comb after invalidation is covered
  by `invalidated_history_matches_a_fresh_zeroed_comb_at_supported_rates`
  (44.1/48/96/384 kHz); T5 covers Web no-replay and rapid toggles in the chain.

## Alternatives considered

- Keep the three `buffer.fill(0.0)` clears — rejected: removes the allocation
  but still executes the large audio-callback write burst.
- Epoch/generation tags per sample — rejected: more per-sample metadata and
  comparisons for no behaviour gain over a single valid-length counter.
- Zero history lazily on the next Web enable — rejected: moves the same burst
  to a different callback edge and still writes the full buffer.

## Related

[[ADR Index]] · [[ADR-0011 Phase 0 DSP Correctness Hardening]] ·
[[Web Mode Comb Filter]] · [[Audio Signal Flow]]
