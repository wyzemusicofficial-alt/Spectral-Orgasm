# Oversampling measurement (Phase 10 / proposal 04)

**Date:** 2026-12-22 · **Branch:** `gui-neon` · **Tree:** Phase 10 implementation
before the documentation commit (start HEAD `9638df0`). **Re-run:**

```powershell
cargo test --release --test dsp_oversampling aliasing -- --ignored --nocapture
```

The test renders 1 s warm-up + 65,536 host samples at 44.1 kHz through
`SpectralProcessor` (mono path), applies a 4-term Blackman-Harris window and a
65,536-point `realfft` FFT. It reports energy in 20 Hz–20 kHz outside the source
fundamental and its harmonics (`non-harmonic energy`, dBFS RMS), the highest
non-harmonic bin (`worst inharmonic spur`, dBFS amplitude) and the peak sample.

## Probe corrections (recorded before using the gate)

- **Frequency:** the proposal's literal 6.3 kHz tone is exactly `44.1/7`. Every
  harmonic of a 6.3 kHz tone therefore folds back onto another harmonic, so
  non-harmonic energy sat at the FFT floor for all factors (off −24.65 dBFS
  total non-fundamental, worst inharmonic ≈ −117 dBFS; no measurable
  improvement). The gate probe is **6.173 kHz** instead, keeping the same
  high-audio-band regime while folded components are inharmonic. (Literal
  6.3 kHz numbers are preserved in the final notes below.)
- **Level:** a sine at −1 dBFS peak (0.891) never reaches the default ±1.0
  safety-clip clamp, so it never exercises the nonlinearity. The probe is
  **−1 dBFS RMS** (peak ≈ 1.2606, +2.0 dBFS peak) with `safety_clip` on and the
  default hard clamp at 0 dBFS threshold — the clip is driven as intended.
- **Web scenario parameters:** proposal text specifies `feedback 0.95` and
  `input gain +12 dB` only. Everything else stays at factory defaults
  (`web_mode` on, band comb feedback 0.95, comb mix 50 %, delays 5/3/1.5 ms,
  `safety_clip` off, neutral shaper).

## Final measurement

Scenarios: `safety_clip` on (hard clip at 0 dBFS) with the 6.173 kHz probe; and
Web mode with feedback 0.95 + input gain +12 dB. `off` is the bit-exact
reference (`oversample = 0`).

| Scenario | Factor | Non-fund. energy dBFS | Non-harmonic energy dBFS | Worst inharmonic spur dBFS (Hz) | Improvement vs off (energy / worst) | Peak |
|---|---|---:|---:|---:|---:|---:|
| safety clip | off | −16.62 | −24.65 | −28.36 (13234.8) | — | 1.0000 |
| safety clip | 2× | −17.34 | −41.69 | −48.09 (7951.1) | **+17.04 / +19.73 dB** | 1.0285 |
| safety clip | 4× | −17.36 | −54.41 | −58.83 (2617.0) | **+29.76 / +30.47 dB** | 1.0290 |
| web 0.95 +12 dB | off | −1.88 | −14.46 | −19.21 (13234.8) | — | 2.0000 |
| web 0.95 +12 dB | 2× | −2.31 | −30.05 | −36.80 (16740.7) | **+15.59 / +17.59 dB** | 2.0000 |
| web 0.95 +12 dB | 4× | −2.35 | −40.40 | −46.36 (2617.0) | **+25.95 / +27.15 dB** | 1.9702 |

**Gate (§7 item 2): ≥ 10 dB at 2× and ≥ 15 dB at 4×.** Both scenarios pass on
both energy and worst-spur metrics; the worst scenario margin is **15.59 dB at
2×** and **25.95 dB at 4×** (web non-harmonic energy). The axis tick "worst
Hz" is the worst inharmonic bin, not the highest harmonic.

### What the measurement forced

1. **First pass (proposal's 6.3 kHz, peak -1 dBFS):** no useful aliasing signal
   (6.3 kHz = fs/7 aliases onto harmonics; clip never engaged). Numbers kept
   above as the reason for the detuned/RMS probe.
2. **Internal ±2.0 clamp + a host-rate ±2.0 clamp after decimation:** the
   decimation filter rings above ±2 on a hard-limited internal waveform (web
   peak 2.18), and the host-rate clamp re-introduced host-rate aliasing.
   Web improvement collapsed to **+5.65 dB / +6.65 dB** at 2×/4× (gate failed).
   Without any post-decimation clamp the hostile-input robustness test failed
   (2.68 > ±2.0 at 2×).
3. **Shipped resolution:** the oversampled internal finalizer uses a
   **1.8 internal ceiling** (leaves ~11 % room for the ~9 % Gibbs overshoot of
   the band-limited hard-limited signal), and the host-ceiling helper still
   enforces the documented **±2.0** after decimation for hostile/worst-case
   inputs. The off path keeps the exact ±2.0 clamp and stays bit-identical.
   This is recorded in ADR-0016.

## Cost versus proposal estimates

Final full run (`cargo bench --bench dsp_benchmarks`, 2026-12-22, 19 cases,
criterion slope point estimates): `full_process_stereo_sample` **301.47 ns**,
`..._oversample_2x` **674.27 ns** = **2.24×** baseline (overhead ≈ 71 ns),
`..._oversample_4x` **1331.03 ns** = **4.42×** baseline (overhead ≈ 125 ns).
Proposal estimates were ≈2.1× / ≈4.1× (resampler alone 10–30 ns/stereo sample).
The total is **6–8 % above the ratio estimate**; the scalar polyphase loops are
the reason resampler-only cost exceeds the estimate. Default off pays zero
resampler work. See [[Benchmarks]] and `docs/bench_after.md`.

## Filter / rate notes

- Stage A: 65-tap Kaiser-windowed half-band (pair count 16), stage B: 33-tap
  half-band (pair count 8); both unity DC, center tap 0.5, exact-zero even taps;
  fixed ring buffers, allocation-free processing.
- Host latency: **32 samples at 2×**, **40 at 4×**, reported through
  `ProcessContext::set_latency_samples` only when it changes. Impulse peak
  matches the reported latency (relative to the neutral chain's fixed 1-sample
  all-pass peak) within ±1 sample.
- Internal-rate cap **768 kHz**: 4× allowed up to a 192 kHz host, 2× up to
  384 kHz; higher requests clamp to the next lower factor (off at > 384 kHz
  for 2×). Comb buffers are reserved in `new()`/`activate()` for
  `ceil(0.05 * max_internal_rate) + 1` samples, never in `process()`.
