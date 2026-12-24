---
title: Three-Band Crossover
role: dsp
verification: verified
verified_on: 2026-12-18
sources: [src/dsp/crossover.rs, src/dsp/biquad.rs, src/gui/analyzer.rs]
---

# Three-Band Crossover

**Code:** `src/dsp/crossover.rs` (`ThreeBandCrossover`), `src/dsp/biquad.rs`
(`LinkwitzRileyFilter`, `BiquadFilter`, `BiquadCoeffs`).
**Status:** verified against source 2026-12-18.

## Topology (verified)

Two cascaded split stages produce three bands:

```
dry ──► LR split @ low_freq  ──► low
            └─ rest ──► LR split @ high_freq ──► mid
                                     └─ rest ──► high
```

- `low_split = LinkwitzRileyFilter::new(sr, low_freq)` (default 200 Hz)
- `high_split = LinkwitzRileyFilter::new(sr, high_freq)` (default 4000 Hz)
- `process()` returns `(low, mid, high)` — mid is the "high output of the low split"
  filtered again by the high split's lowpass.

**D5 flat three-band sum (2026-12-18):** an LR4 split's low+high sum is an all-pass, not
zero-phase. The low band is compensated with a second-order all-pass at the **high split
frequency** (`BiquadCoeffs::allpass` / `BiquadFilter`), refreshed by the same >0.1 Hz rule
and reset with the crossover. All three raw bands are then summed for the Mix/Delta
reference (D4, [[ADR-0011 Phase 0 DSP Correctness Hardening]]):
`low' + mid' + high' = AP_high · LP2_low + HP2_low · (LP2_high + HP2_high)`, flat in
magnitude across 20 Hz–20 kHz within f32 coefficient precision (48 kHz worst 0.075 dB,
44.1 kHz 0.071 dB; 96 kHz f32 low-split ≤41 Hz corner 0.370 dB logged separately).
All-pass does not flatten phase: Mix 0% is the phase-shifted crossover sum, not bit-exact
bypass.

Each `LinkwitzRileyFilter` is a **4th-order Linkwitz-Riley**: two identical 2nd-order
sections in series (LP1→LP2 for the lowpass branch, HP1→HP2 for the highpass branch),
both tuned to `Q = FRAC_1_SQRT_2 ≈ 0.7071` (the Butterworth Q required for LR alignment —
code comment: "Butterworth Q for Linkwitz-Riley alignment").

## Coefficient math (verified, `BiquadCoeffs`)

RBJ cookbook style, normalized by `a0`:

- **Lowpass:** `b0 = (1−cos ω)/2`, `b1 = 1−cos ω`, `b2 = (1−cos ω)/2`,
  `a1 = −2 cos ω`, `a2 = 1−α`, with `ω = 2π f/fs`, `α = sin ω / (2Q)`.
- **Highpass:** `b0 = b2 = midpoint(1, cos ω)` (i.e. `(1+cos ω)/2`),
  `b1 = −(1+cos ω)`, same `a1`/`a2`.
- Guards (verified): non-finite/≤0 sample rate or frequency → identity coeffs;
  frequency clamped to `[1, 0.49·fs]`; Q clamped `[0.1, 10]`; `|a0| < 1e-10` → identity.

## Filter runtime (verified, `BiquadFilter::process`)

- **Direct Form II Transposed** per sample.
- **Denormal flushing** on both states: `|z| < 1e-20 → 0`.
- **NaN/Inf guard:** non-finite output resets the states and returns 0.
- State: `z1`, `z2` per section; `reset()` zeroes them.

## Update behaviour (verified)

- `set_frequency()` only recomputes when the delta is **> 0.1 Hz**; the frequency is
  clamped to `[20, 0.45·fs]`.
- `update_sample_rate()` recomputes only when the rate moves **> 0.1 Hz** and re-clamps.
- Coefficient updates are **instantaneous** (no coefficient interpolation/morph) — during
  automated crossover sweeps, section coefficients jump per block. Whether this is audible
  as zipper/click is **unverified** (candidate experiment, see [[DSP Research Index]]).

## Measured/documented properties

- LR4 property: LP + HP sum to an all-pass (flat magnitude, −12 dB/oct each side, −6 dB at
  crossover where they overlap). `test_linkwitz_riley_flat_response` checks the LR4 sum;
  the low-band compensation makes the actual three-band sum flat (worst 0.075 dB at 48 kHz
  in T1, including real-render extrema; see
  [[ADR-0011 Phase 0 DSP Correctness Hardening]]).
- `test_biquad_stability` processes 10 000 samples and asserts finite output.

## GUI coupling (verified)

`src/gui/analyzer.rs` evaluates the **real `BiquadCoeffs`** LR4 magnitude response (low LP
at `low_freq`, mid = HP at `low_freq` + LP at `high_freq`, high HP at `high_freq`) with
`biquad_response` / `lr4_db` — matching the DSP filters. The unit test
`lr4_curve_matches_cutoff_slope_and_flat_sum` checks the −6.02 dB cutoff point, the
~24 dB/oct slopes and the flat three-band sum. (The old hand-written `1/(1+r²)` LR2-shaped
approximation was replaced during hardening; see [[Documentation Discrepancy Log]].)
The visual overlay does not plot the low-band all-pass phase (magnitude-only display).

## Related

[[Audio Signal Flow]] · [[Parameter Architecture]] (crossover params) ·
[[Spectrum Analyzer]] (what the plot shows) · [[Benchmarks]] (`crossover_process_sample`)
