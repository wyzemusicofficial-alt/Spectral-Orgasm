---
title: DSP Research Index
role: dsp-index
verification: verified
verified_on: 2026-11-10
sources: [src/dsp/]
---

# DSP Research Index

Map of the algorithm notes in this folder. Every note describes **what the code actually
does** (verified against `src/dsp/` and `src/spectrum.rs` on 2026-11-10), with theory
kept to what's needed to understand or modify the implementation.

Anything *not yet implemented* is marked `proposal` — see [[Vault Conventions]].

## The five DSP blocks

| Note | Block | Code | One-line summary |
|---|---|---|---|
| [[Three-Band Crossover]] | band split | `dsp/crossover.rs`, `dsp/biquad.rs` | two LR4 (cascaded Butterworth) splits: low/rest then mid/high |
| [[Transient Shaper]] | per-band shaping | `dsp/transientshaper.rs` | fast-vs-slow envelope difference → attack/sustain gain split |
| [[Envelope Follower]] | detection core | `dsp/transientshaper.rs` (`EnvelopeFollower`) | one-pole peak follower with independent attack/release coefficients |
| [[Web Mode Comb Filter]] | optional tone network | `dsp/combfilter.rs` | per-band feedback comb, dynamic interpolated buffer (50 ms at max internal rate), 20 ms delay glide |
| [[DC Blocker and Safety Clip]] | protection stages | `dsp/chain.rs` | ~20 Hz one-pole DC blocker (input side) + optional ±1 fs clip (output side) + host ±2 ceiling |
| Oversampling | optional resampler | `dsp/oversample.rs` | two cascaded 65/33-tap linear-phase half-band FIR stages around the whole chain (2x/4x; 32/40 host-sample latency; [[ADR-0016 Oversampling and Latency Reporting]]) |

Plus the **analysis** chain (not in the audio path):
[[Spectrum Analyzer]] — GUI-thread FFT-2048 Hann/realfft over the rtrb stream.

The orchestration layer that connects them: [[Audio Signal Flow]] (`dsp/chain.rs`).

## Signal-flow order (verified)

```
input → [×input_gain] → [DC blocker?] → LR4 3-band split
      → per band: transient shaper → ×band gain → [comb? if WEB]
      → sum → wet → [Δ ? wet−dry : dry⇄wet mix] → ×output_gain → [clip ±1?] → clamp ±2
```

## Shared implementation traits (verified across all blocks)

- **Sample-rate aware**: every block has `update_sample_rate()` re-deriving coefficients
  or delay lengths; `SpectralProcessor::update_sample_rate()` fans out to all of them.
- **Change guards**: coefficients/delay times only recompute when the value moved beyond a
  small epsilon (0.1 Hz / 0.001 ms / 0.1 sample-rate) — avoids per-block transcendental math.
- **Cached conversions**: dB→linear gains are cached per changed value in
  `TransientProcessor` (2026-11-10) so the hot path does no `powf` when parameters are
  stable — see [[Transient Shaper]].
- **Safety clamps everywhere**: envelope ≤10, transient output ±10, comb output ±10,
  non-finite → 0.0, final output ±2 — runaway states cannot reach the host.
- **Denormal hygiene**: DC blocker and biquad states flush sub-1e-20 values to 0.
- **No allocation after construction**: all state is fixed-size fields/vecs created before
  processing starts ([[Threading and Real-Time Safety]]).

## Open research questions (proposal / unverified)

- Per-band envelope multipliers default to 1.0 fast / 4.0 slow — the *musical* rationale
  for 4× is documented only as "slower detection for low frequencies" in comments
  (`params.rs`); no measurement notes exist yet.
- Oversampling (Phase 10) measured gate: aliasing/non-harmonic energy improves ≥15.6 dB
  at 2x and ≥26 dB at 4x on the corrected probe; unmeasured: transient pre-ringing
  audition, host restart behaviour, factor change while playing (`MANUAL_TESTS.md` §Phase 10).
- Open question: 4x at high host rates (`> 192 kHz`) falls back to 2x or off; whether the
  CPU cost (2.24x / 4.42x measured) is acceptable on slower machines is not measured.
- ~~Comb delay changes jump in integer samples with no interpolation~~ — fixed
  2026-12-12 (fractional interpolation + 20 ms glide; [[ADR-0008 Interpolated Smoothed Comb Delay]]).
  Audibility of the old clicks remains unmeasured (manual test pending).
- Crossover coefficient updates are instant (no morph smoothing) — zipper/click behaviour
  during automation unmeasured.

Use [[DSP Experiment]] when recording measurements for these questions.
