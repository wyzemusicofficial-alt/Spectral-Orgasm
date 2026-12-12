---
title: Three-Band Crossover
role: dsp
verification: verified
verified_on: 2026-11-10
sources: [src/dsp/crossover.rs, src/dsp/biquad.rs, src/gui/analyzer.rs]
---

# Three-Band Crossover

**Code:** `src/dsp/crossover.rs` (`ThreeBandCrossover`), `src/dsp/biquad.rs`
(`LinkwitzRileyFilter`, `BiquadFilter`, `BiquadCoeffs`).
**Status:** verified against source 2026-11-10.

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

- LR4 property: LP + HP sum to all-pass (flat magnitude, −12 dB/oct each side, −6 dB at
  crossover where they overlap). The unit test `test_linkwitz_riley_flat_response`
  asserts `|low + high − input| < 0.5` for an impulse-ish input at 1 kHz (loose tolerance
  because of phase).
- `test_biquad_stability` processes 10 000 samples and asserts finite output.

## GUI coupling (verified)

`src/gui/analyzer.rs` draws the *idealized* LR4 magnitude response over the spectrum for
visualisation:

```rust
lr4_db:  LP = 1/(1+r²),  HP = r²/(1+r²),   r = f / cutoff
mid_db  = HP(f, low) + LP(f, high)          (summed in dB domain)
```

This is an **analytic approximation**, not the response of the real cascade. The formula
`1/(1+r²)` (and `r²/(1+r²)`) is the *squared 1st-order* — i.e. **Linkwitz-Riley 2nd
order** — shape: correct −6 dB at the crossover point (matches LR4 there) but **12 dB/oct
slopes**, whereas the real cascade of two Butterworth-Q 2nd-order sections is
**24 dB/oct** away from the crossover. Audio always uses the real biquads; the on-screen
curve is indicative only. (The code comment calling it "Fourth-order" is imprecise —
documented here rather than treated as a bug.)

## Related

[[Audio Signal Flow]] · [[Parameter Architecture]] (crossover params) ·
[[Spectrum Analyzer]] (what the plot shows) · [[Benchmarks]] (`crossover_process_sample`)
