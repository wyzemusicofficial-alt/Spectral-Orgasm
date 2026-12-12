---
title: Web Mode Comb Filter
role: dsp
verification: verified
verified_on: 2026-11-10
sources: [src/dsp/combfilter.rs, src/dsp/chain.rs, src/params.rs]
---

# Web Mode Comb Filter

**Code:** `src/dsp/combfilter.rs` (`CombFilter`), gated in `src/dsp/chain.rs`.
**Status:** verified against source 2026-11-10.

"Web mode" runs one feedback comb filter **per band per channel** (6 instances) to
colour each band. Toggled by the `web_mode` bool param (GUI: WEB toggle + collapsible
"WEB MODE CONTROLS" panel).

## Topology (verified, `process()`)

```
read_pos  = write_pos − delay_samples   (mod buffer_len)
delayed   = buffer[read_pos]
out       = input + delayed × feedback          ← feedback comb (feed-forward sum not used)
out       = is_finite(out) ? clamp(out, −10, 10) : 0
buffer[write_pos] = out
write_pos = wrap(write_pos + 1, buffer_len)     ← increment + compare (2026-11-10; was % modulo)
return input × (1 − mix) + out × mix            ← wet/dry blend
```

This is an **accumulator-style feedback comb**: the buffer stores the *feedback sum*
(`input + fb·delayed`), so `out` fed back contains all recirculated taps — equivalent to
`y[n] = x[n] + g·y[n−D]`, with the wet output being `y` itself. Mixing `y` with `x`
gives the classic resonator/flanger/short-delay colouring depending on delay/feedback.

## Verified parameters & limits

| Setting | Range | Default (low/mid/high) | Enforcement |
|---|---|---|---|
| delay | 0.1–50 ms (`MAX_DELAY_MS`) | 5.0 / 3.0 / 1.5 ms | `set_delay_ms` clamps; sample count `clamp(1, MAX_DELAY−1)` |
| feedback | −0.95…+0.95 | 0.5 (all bands) | `set_feedback` clamps — prevents runaway |
| mix | 0–100 % | 50 % (all bands) | `set_mix` clamps 0..1 |

- `MAX_DELAY_SAMPLES = 10_000` — comment: enough for 50 ms @ 192 kHz (9600) + headroom;
  also covers 44.1/48/88.2/96 kHz. Buffer is `vec![0.0; 10_000]` **allocated once in
  `new()`** — never resized; the RT path only indexes it ([[Threading and Real-Time Safety]]).
- Output safety: ±10 clamp + non-finite → 0 (same defensive pattern as the transient stage).
- Since 2026-11-10 the write pointer wraps with `write_pos += 1; if write_pos >= len { 0 }`
  instead of `% buffer_len` — same result, avoids an integer division per sample per comb
  (output-identical change). Measured cost 2026-11-10: **1.80 ns per sample** ([[Benchmarks]]).
- `update_sample_rate` preserves the delay **time** (recomputes samples from stored ms),
  only when the rate moves > 0.1 Hz.
- `reset()` fills the buffer with zeros and rewinds `write_pos`.

## Integration (verified, `chain.rs`)

- Each block, `prepare_block` pushes delay/feedback/mix to all six combs **unconditionally**
  (comment: "always keep params fresh so toggling WEB on is instant").
- In `ChannelProcessor::process`, combs run **after** the transient shaper and band gain,
  only when `vals.web_mode` — so wet = Σ comb(band).

## Audible character (derived, not measured)

- Positive feedback ≈ 0.5 → resonance/colouration peaking at multiples of `fs/delay`;
  low band 5 ms ≙ 200 Hz spacing, mid 3 ms ≙ 333 Hz, high 1.5 ms ≙ 667 Hz (spacing =
  1/delay_seconds — derived arithmetic, not a listening result).
- Negative feedback inverts successive taps (thinner, "hollow" resonance).
- At delay < ~2 ms on high band this approaches short-delay/flanger territory — but
  there is **no LFO/modulation**: Web mode is static comb colouring only.

## Known concerns (see [[Known Bugs and Technical Debt]])

- **Delay changes jump in integer samples with no interpolation or crossfade** — dragging
  the Delay slider while audio plays reads from a suddenly-shifted position; click
  magnitude **unmeasured** (experiment candidate: [[DSP Experiment]]).
- Feedback is not smoothed-interpolated either (param smoother exists — Linear 5 ms —
  applied to the *value*, but `delay_samples` itself is recomputed as an integer each
  block when it changes > 1 sample).

## Related

[[Audio Signal Flow]] · [[Parameter Architecture]] (web params) ·
[[Feature Inventory]] (Web toggle) · [[Benchmarks]] (combs not separately benched — gap)
