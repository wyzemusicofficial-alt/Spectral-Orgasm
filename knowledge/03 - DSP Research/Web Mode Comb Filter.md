---
title: Web Mode Comb Filter
role: dsp
verification: verified
verified_on: 2026-12-22
sources: [src/dsp/combfilter.rs, src/dsp/chain.rs, src/dsp/band.rs, src/params.rs]
---

# Web Mode Comb Filter

**Code:** `src/dsp/combfilter.rs` (`CombFilter`), gated in `src/dsp/chain.rs`; one comb per
band inside `BandState` (`src/dsp/band.rs`).
**Status:** verified against source 2026-12-20.

"Web mode" runs one feedback comb filter **per band per channel** (6 instances) to
colour each band. Toggled by the `web_mode` bool param (GUI: WEB toggle + collapsible
"WEB MODE CONTROLS" panel).

## Topology (verified, `process()`)

```
delay     += (delay_target − delay) × coeff      ← one-pole glide, 20 ms τ (2026-12-12)
i          = floor(delay);  f = delay − i
s0         = buffer[write_pos − i]              (mod buffer_len)
s1         = buffer[write_pos − i − 1]
delayed    = s0 + f × (s1 − s0)                  ← linear fractional-delay interpolation
out        = input + delayed × feedback          ← feedback comb (feed-forward sum not used)
out        = is_finite(out) ? clamp(out, −10, 10) : 0
buffer[write_pos] = out
write_pos  = wrap(write_pos + 1, buffer_len)     ← increment + compare (2026-11-10; was % modulo)
return input × (1 − mix) + out × mix            ← wet/dry blend
```

This is an **accumulator-style feedback comb**: the buffer stores the *feedback sum*
(`input + fb·delayed`), so `out` fed back contains all recirculated taps — equivalent to
`y[n] = x[n] + g·y[n−D]`, with the wet output being `y` itself. Mixing `y` with `x`
gives the classic resonator/flanger/short-delay colouring depending on delay/feedback.

## Verified parameters & limits

| Setting | Range | Default (low/mid/high) | Enforcement |
|---|---|---|---|
| delay | 0.1–50 ms (`MAX_DELAY_MS`) | 5.0 / 3.0 / 1.5 ms | `set_delay_ms` clamps, sanitises non-finite; fractional sample target clamped to `buffer.len() - 1` (at least 1) |
| feedback | −0.95…+0.95 | 0.5 (all bands) | `set_feedback` clamps — prevents runaway |
| mix | 0–100 % | 50 % (all bands) | `set_mix` clamps 0..1 |

- **Dynamic capacity (Phase 10, ADR-0016):** each comb allocates
  `vec![0.0; ceil(0.05 × max_rate) + 1]` in `new()` for its host rate;
  `SpectralProcessor::new()` / `update_sample_rate()` grow it via fallible
  `try_reserve_exact` (`ensure_capacity_for_rate`) so a 50 ms delay fits at
  `max_internal_rate(host)` (up to 4× host, 768 kHz cap). At 44.1 kHz/4× that is 8,821 slots
  per comb; at 192 kHz/4× 38,401. Six instances (2 channels × 3 bands). No resizing ever
  happens in `process()` / `prepare_block()`; `activate()` returns `false` if reservation
  fails.
- **Fractional delay since 2026-12-12:** `delay_target`/`delay_current` are `f32` sample
  counts; `process()` linearly interpolates between the two neighbouring taps.
- **Click-free changes:** `delay_current` glides to `delay_target` with a one-pole,
  20 ms time constant (`DELAY_SMOOTHING_MS`) evaluated per sample — no division, no
  allocation. The first delay value after construction/reset is applied directly
  (`primed` flag) so startup does not ramp.
- Output safety: ±10 clamp + non-finite → 0 (same defensive pattern as the transient stage).
- Since 2026-11-10 the write pointer wraps with `write_pos += 1; if write_pos >= len { 0 }`
  instead of `% buffer_len` — same result, avoids an integer division per sample per comb.
  The fractional read also uses branch-based wrap, not `%`.
- `update_sample_rate` preserves the delay **time** (rescales both current and target from
  stored samples), only when the rate moves > 0.1 Hz; invalid rates (0, NaN, inf) are
  ignored.
- `reset()` calls `invalidate_history()` (sets `valid_len = 0`, O(1)), rewinds
  `write_pos`, snaps the delay to target and re-primes it. `invalidate_history()` remains
  O(1); `ensure_capacity_for_rate` is the only method that can grow the buffer and resets
  the ring after growth (activation only).
- **Toggle hygiene (D2, 2026-12-18; ADR-0012 2026-12-19):** switching Web on/off
  crossfades over **10 ms** in `ChannelProcessor`; when the off-fade settles, every comb calls
  `CombFilter::invalidate_history()` (O(1), drops `valid_len`; stale samples are unreadable and
  never replayed) instead of a 19,201-float memset. Activation/reset snap Web state without a
  fade and reset/invalidate history. Reads beyond `valid_len` return silence; bit-identical to a
  fresh zeroed comb at 44.1/48/96/384 kHz.

## Integration (verified, `chain.rs`)

- Each block, `SpectralProcessor::prepare_block` calls `ChannelProcessor::apply_block` on
  both channels; `BandState::apply_block` pushes delay/feedback/mix to all six combs
  **unconditionally** (comment: "always keep params fresh so toggling WEB on is instant").
- In `ChannelProcessor::process_with_input_gain`, combs run **after** the transient shaper
  and band gain. Fully-on Web (`web_mix == 1.0`) takes the original comb-only path
  (`wet = Σ comb(band)`); fully-off skips the combs; a moving 10 ms fade blends the
  pre-Web sample with the comb output per band. Comb state is only advanced while the
  fade/Web is active.

## Audible character (derived, not measured)

- Positive feedback ≈ 0.5 → resonance/colouration peaking at multiples of `fs/delay`;
  low band 5 ms ≙ 200 Hz spacing, mid 3 ms ≙ 333 Hz, high 1.5 ms ≙ 667 Hz (spacing =
  1/delay_seconds — derived arithmetic, not a listening result).
- Negative feedback inverts successive taps (thinner, "hollow" resonance).
- At delay < ~2 ms on high band this approaches short-delay/flanger territory — but
  there is **no LFO/modulation**: Web mode is static comb colouring only.

## Known concerns (see [[Known Bugs and Technical Debt]])

- **Resolved 2026-12-12:** delay changes used to jump in integer samples with no
  interpolation (slider-drag clicks) and the 10 000-sample buffer could not hold 50 ms
  above ~200 kHz. Both fixed: fractional interpolated delay + 20 ms glide. **Phase 10
  (2026-12-22)** replaced the fixed 19,201-sample buffer with per-instance capacity sized
  for `max_internal_rate(host)` (up to 4x at 192 kHz = 768 kHz internal, 38,401 slots per
  comb). Audibility of the old clicks was never measured; the new behaviour is verified
  numerically, not in a DAW.
- Feedback is still not separately smoothed (the param smoother feeds a value, and
  `set_feedback` clamps per block); no known click mechanism reported.

## Related

[[Audio Signal Flow]] · [[Parameter Architecture]] (web params) ·
[[Feature Inventory]] (Web toggle) · [[Benchmarks]] (combs not separately benched — gap)
