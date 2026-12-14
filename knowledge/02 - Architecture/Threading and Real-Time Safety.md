---
title: Threading and Real-Time Safety
role: architecture
verification: verified
verified_on: 2026-11-10
sources: [src/lib.rs, src/dsp/chain.rs, src/dsp/combfilter.rs, src/spectrum.rs, src/gui/mod.rs, src/presets.rs, Cargo.toml]
---

# Threading and Real-Time Safety

The plugin's threading model and the rules that keep the audio callback real-time safe.
Verified against source 2026-11-10.

## Threads

| Thread | Owner | Work |
|---|---|---|
| **Audio (RT)** | host | `SpectralOrgasm::process()` — param snapshot, `prepare_block`, per-sample DSP, ring-buffer push |
| **GUI** | `nice-plug-egui` / baseview window | editor `ui()` pass: drain ring buffer, FFT, painting, param writes via `ParamSetter` |
| **(dev) preview signal** | `src/bin/preview.rs` | background thread pushing a synthetic signal into the ring buffer — preview harness only |
| Host callbacks | host | `activate`/`reset`/`editor` — not on the RT path |

`SharedPresetManager` wraps a `std::sync::Mutex<PresetManager>`, but it is **only locked
by the GUI thread** (preset save/load/list happen inside the editor pass) — it is never
shared with the audio thread.

## RT-safety properties of `process()` (verified by inspection)

- **No locks.** No `Mutex`/`RwLock` is ever acquired on the audio path. Parameter values
  are read through `nice-plug`'s atomics (`FloatParam::value()`, `atomic_float::AtomicF32`).
- **No heap allocation per block/sample.** `ProcessingValues` and `CombParams` are
  `Copy` stacks structs; all state lives in pre-allocated structs:
  - `CombFilter.buffer`: `Vec<f32>` with fixed 19 201 elements (50 ms @ 384 kHz plus one
    interpolator guard slot), allocated **once** in
    `CombFilter::new()` (called from plugin construction / `ChannelProcessor::new`), never
    resized afterwards; delay is a fractional `f32` sample count read with linear
    interpolation and a 20 ms one-pole glide ([[ADR-0008 Interpolated Smoothed Comb Delay]]);
  - crossover/transient/comb state: plain `f32` fields;
  - the FFT, window, and analyzer vectors live on the **GUI side** only.
- **Cross-thread channel is lock-free and non-blocking**: `rtrb::RingBuffer` (SPSC).
  `push()` returns `Result`; the code does `let _ = push(...)` — when the GUI falls behind
  and the 8192-slot buffer fills, samples are **dropped**, never blocking the audio thread.
- **No I/O, no logging, no `unwrap()` on fallible external state** in the process path
  (parameter reads can't fail; `get_mut(n)` on the sample frame is index-bounded).
- **Denormal / NaN hygiene** (avoids CPU spikes and stuck filters):
  DC blocker and biquad states flush `|v| < 1e-20` to 0; comb output and transient output
  have `is_finite()` guards with fallback 0.0; every stage clamps its output
  (transient ±10, comb ±10, final ±2). Since 2026-12-14 the host path also enables
  nice-plug's `unsafe_flush_denormals` feature, so `process_wrapper` sets FTZ for the
  duration of `process()` and restores the caller's state afterwards.

## Cross-thread data map (verified)

```
audio thread                          GUI thread
─────────────                         ──────────
params atomics  ◄── ParamSetter ───── widget writes (begin/set/end_set_parameter)
(rtrb Producer) ── 8192 f32 ────────► (rtrb Consumer in SpectrumAnalyzer)
AtomicF32 sample_rate ── Relaxed ───► analyzer frequency axis
EguiEditorState / RepaintNotifier ─── editor window open/close & repaint ping
```

- Sample-rate sharing: `activate()` stores with `Ordering::Relaxed`; GUI loads the same
  way — a plain float word, no synchronization needed beyond atomicity.
- Repaint pacing: GUI requests repaint every **16 ms** (`request_repaint_after`) — ~60 Hz
  analyzer updates without free-running the CPU.

## ⚠️ Enforcement gap (verified)

The older `Spectral_Orgasm_MEMORY.md` claims `assert_no_alloc` is in dev-dependencies and
that the process path is checked. **Current `Cargo.toml` contains no `assert_no_alloc`,
no RT-safety test, and no CI check** — allocation-freedom is a convention maintained by
code review, not machine-enforced. Options (proposal, not implemented): re-add
`assert_no_alloc` around `process()` in tests, add an RT-stress test, or adopt
`assert_no_alloc`-style attributes in debug builds.

## Rules for contributors / agents

1. Never introduce `Mutex`, `Arc::get_mut`, `Vec::push`/`String` building, file/network I/O,
   or `println!`/`log` calls reachable from `process()`.
2. New audio→GUI data must go through the existing `rtrb` buffer (or a new SPSC `rtrb`
   ring) or an atomic — never a lock shared with the RT thread.
3. Buffers must be allocated in constructors/`activate()` (which runs off the RT path),
   not while processing.
4. Keep parameter smoothing (`SmoothingStyle`) on any new continuous parameter that the
   DSP reads per sample/block.
5. If in doubt, see [[Audio Signal Flow]] for exactly which functions run per block vs.
   per sample.

## Related

[[Codebase Architecture]] · [[Audio Signal Flow]] · [[Spectrum Analyzer]] ·
[[ADR-0003 Lock-Free rtrb Analyzer Bridge]]
