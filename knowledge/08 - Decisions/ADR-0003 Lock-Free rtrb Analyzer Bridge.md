---
title: ADR-0003 Lock-Free rtrb Analyzer Bridge
type: adr
status: accepted
date: inferred
verification: verified
verified_on: 2026-11-10
sources: [Cargo.toml, src/lib.rs, src/spectrum.rs, src/dsp/chain.rs]
---

# ADR-0003: Audio→GUI via `rtrb` SPSC ring, FFT on the GUI thread

## Context

The editor shows a live spectrum of the plugin's output. The audio thread must not block,
allocate, or wait on the GUI; FFT work is far too expensive for a hard-real-time callback
anyway. (Older notes mention `ringbuf 0.3` and `assert_no_alloc`; current code uses
**`rtrb 0.3.5`** and has no alloc assertions — see [[Documentation Discrepancy Log]] row 2.)

## Decision (verified in code)

- **`rtrb::RingBuffer::<f32>::new(8192)`** created at plugin construction:
  `Producer` stays in `SpectralOrgasm` (audio thread), `Consumer` is owned by
  `SpectrumAnalyzer` (GUI thread).
- Audio thread pushes the **mono mix of the processed output** per sample with
  `let _ = push(…)` — **drop-on-full**, never blocks.
- **All FFT work happens on the GUI thread** (`SpectrumAnalyzer::process_fft()` first
  statement of `ui()`): drain → rolling 2048 buffer → Hann → `realfft` → dB bins → paint.
- Sample-rate sharing rides a separate `Arc<AtomicF32>` (Relaxed ordering both ways).
- No other audio→GUI channel exists; parameter reads flow the other direction through
  the framework's atomics + `ParamSetter`.

## Consequences

- ✅ Zero locks/allocations on the RT path from the visualization feature; audio survives
  a stalled/frozen GUI (samples drop, stream continues).
- ✅ FFT cost and its allocations (window/input/output vecs, planner) are off the RT
  thread entirely.
- ⚠️ 8192 samples ≈ 186 ms @ 44.1 kHz of backlog: if the GUI pauses longer, older samples
  are **dropped** (spectrum jumps on resume — acceptable, display-only).
- ⚠️ Enforcement is conventional — nothing machine-checks the RT path today
  (tech-debt #5, [[Threading and Real-Time Safety]]).
- ⚠️ The drain uses `Vec::remove(0)` per sample (O(n), GUI thread only) — minor debt #9.

## Alternatives considered

- Computing FFT on the audio thread: rejected (RT cost, allocation planner use).
- `std::sync::mpsc`: allocating/unbounded growth + no drop-on-full semantics.
- `ringbuf` crate (previous notes): superseded by `rtrb`; both are SPSC — migration was
  low-risk, no design change.
- Sharing `Arc<Mutex<Vec>>`: explicitly forbidden by the project's RT rules.

## Related

[[Threading and Real-Time Safety]] · [[Spectrum Analyzer]] · [[Dependencies and Compatibility]]
