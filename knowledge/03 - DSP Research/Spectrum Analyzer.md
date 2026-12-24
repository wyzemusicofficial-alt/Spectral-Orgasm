---
title: Spectrum Analyzer
role: dsp
verification: verified
verified_on: 2026-11-10
sources: [src/spectrum.rs, src/lib.rs, src/gui/analyzer.rs, src/bin/preview.rs]
---

# Spectrum Analyzer

**Code:** `src/spectrum.rs` (`SpectrumAnalyzer`) + rendering in `src/gui/analyzer.rs`.
**Status:** verified against source 2026-11-10.

The live spectrum is **analysis-only** (never in the audio path): the audio thread pushes
samples into a lock-free ring buffer; the **GUI thread** drains it and runs the FFT.

## Data path (verified)

```
audio thread:  push( mono-mix of OUTPUT )   ← (l+r)/2 for stereo, out for mono
                rtrb::RingBuffer::<f32>::new(8192)      ← drop-on-full, never blocks
GUI thread:    drain consumer in process_fft() (called first thing each ui() frame)
```

Important verified details:
- The tap point is the **processed output** (after mix/gain/clamp), not the input —
  the analyzer shows what the plugin *sends to the host*.
- If the GUI stalls, `push` results are discarded (`let _ = …`) — no audio glitch, but the
  display shows stale data until it resumes.

## FFT settings (verified, `spectrum.rs`)

| Parameter | Value |
|---|---|
| FFT size | `FFT_SIZE = 2048` |
| Bins kept | `BIN_COUNT = 1024` (real FFT half, Nyquist excluded) |
| Window | **Hann**, precomputed: `0.5·(1 − cos(2πi/(N−1)))` |
| Planner | `realfft::RealFftPlanner::<f32>::plan_fft_forward` |
| Normalization | magnitude / 2048, then `20·log10(max(mag, 1e-4))` |
| Display clamp | bins clamped to **[−80, +12] dB** (stored), plot axis **[−60, +6] dB** |
| Rolling buffer | `sample_buffer: Vec` capacity 2048; keeps the most recent 2048 samples |
| Initial state | all bins −80 dB (silence floor) before the buffer fills |

Processing only runs when exactly 2048 samples are buffered; each GUI frame after that
recomputes with the newest data (≈60 Hz — `request_repaint_after(16 ms)` in `gui/mod.rs`).

## Rendering (verified, `gui/analyzer.rs`)

- Plot panel: total height 330 px (`PANEL_H`), graph gutters 10 px sides, reserved
  right gutter 36 px (dB scale), bottom 16 px (freq scale).
- Axes: frequency **log scale 20 Hz–20 kHz**; dB linear −60…+6. Grid lines at
  6/0/−12/−24/−36/−48/−60 dB and 50/100/200/500/1k/2k/5k/10k Hz; labels at 20/100/1k/10k.
- Spectrum drawn as a **closed PathShape fill** (translucent cyan `#38BDF8 @ 0x16`) plus a
  stroked line — `convex_polygon` was wrong for the concave shape (code comment).
- Frequency mapping: `bin_res = (fs/2)/1024` per bin; bins outside 20 Hz–20 kHz skipped.
  Sample rate comes from the shared `AtomicF32` (set in `activate()`), so the axis is
  correct for 44.1/48/96/192 kHz.
- **Crossover overlay**: analytic LR-shaped curves for LOW/MID/HIGH (see
  [[Three-Band Crossover]] for the exact formula and its visual-vs-audio caveat) +
  draggable handles (36 px grab radius, clamping keeps low < high − 100 Hz).
- Header shows live band ranges: `LOW 20 – x Hz`, `MID x – y Hz`, `HIGH y – 20000 Hz`.

## Verified inefficiency (GUI thread only, not RT)

`sample_buffer` removes from the **front** (`remove(0)`) per incoming sample — an O(n)
shift (and a Vec growth reallocation the first time capacity is exceeded). All on the GUI
thread, so audio is unaffected; flagged as minor tech debt
(see [[Known Bugs and Technical Debt]]).

## Standalone preview feed

`src/bin/preview.rs` spawns a thread pushing a synthetic signal (partials at 55/110/440/
1760/5200/9800 Hz with decreasing amplitudes + LCG noise floor) in 441-sample chunks
every 10 ms — i.e. real-time-ish — so the analyzer has realistic input without a DAW.
The preview does **not** run the DSP chain (ring carries the raw test signal).

## Related

[[Threading and Real-Time Safety]] (why FFT is GUI-side) · [[GUI Architecture]] ·
[[Analyzer Interaction]] · [[DSP Research Index]]
