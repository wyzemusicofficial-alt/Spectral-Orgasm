---
title: Threading and Real-Time Safety
role: architecture
verification: verified
verified_on: 2026-12-22
sources: [src/lib.rs, src/dsp/chain.rs, src/dsp/band.rs, src/dsp/combfilter.rs, src/dsp/biquad.rs, src/dsp/oversample.rs, src/dsp/transientshaper.rs, src/spectrum.rs, src/gui/mod.rs, src/presets/, tests/rt_alloc.rs, Cargo.toml]
---

# Threading and Real-Time Safety

The plugin's threading model and the rules that keep the audio callback real-time safe.
Verified against source 2026-12-22.

## Threads

| Thread | Owner | Work |
|---|---|---|
| **Audio (RT)** | host | `SpectralOrgasm::process()` — param snapshot, `prepare_block`, per-sample DSP, ring-buffer push |
| **GUI** | `nice-plug-egui` / baseview window | editor `ui()` pass: drain ring buffer, FFT, painting, param writes via `ParamSetter` |
| **(dev) preview signal** | `src/bin/preview.rs` | background thread pushing a synthetic signal into the ring buffer — preview harness only |
| Host callbacks | host | `activate`/`reset`/`editor` — not on the RT path |

`PresetLibrary` (`src/presets/library.rs`) is owned and called by the GUI thread only, with no
lock; its file I/O happens inside the editor pass and the audio thread never reaches it. The
only other preset thread is the import file window (`src/gui/desktop.rs`), which sends a path
back over an `mpsc` channel.

## RT-safety properties of `process()` (verified by inspection)

- **No locks.** No `Mutex`/`RwLock` is ever acquired on the audio path. Parameter values
  are read through `nice-plug`'s atomics (`FloatParam::value()`, `BoolParam::value()`,
  `IntParam::value()`, `atomic_float::AtomicF32`).
- **No heap allocation per block/sample.** `ProcessingValues`, `BandValues` and `CombParams`
  are `Copy` stack structs (`src/dsp/band.rs` owns the per-band values and per-channel
  `BandState`); all state lives in pre-allocated structs:
  - `CombFilter.buffer`: `Vec<f32>` with per-instance length
    `ceil(0.05 × max_internal_rate) + 1` (50 ms plus one interpolator guard slot);
    reserved in `CombFilter::new()` for the host rate and grown **only** in
    `SpectralProcessor::new()` / `activate()` via fallible `try_reserve_exact`
    (`ensure_capacity_for_rate`), never in `prepare_block` / `process()`. Delay is a
    fractional `f32` sample count read with linear interpolation and a 20 ms one-pole glide
    ([[ADR-0008 Interpolated Smoothed Comb Delay]]);
  - crossover/transient/comb state: plain `f32` fields; `ChannelProcessor` holds
    `bands: [BandState; 3]` (each a `TransientProcessor` + `CombFilter`);
  - `SpectralProcessor.linked_detector: LinkedDetector` (Phase 9): one inline
    `ThreeBandCrossover` + two `[EnvelopeFollower; 3]` arrays (plain fields, no heap),
    constructed in `SpectralProcessor::new()`, re-coefficiented in `update_sample_rate()` and
    cleared in `reset()`; only ticked per sample in linked mode;
  - `SpectralProcessor.oversampler: Oversampler` (Phase 10, ADR-0016): two per-channel
    polyphase half-band state sets (stage A 65-tap / stage B 33-tap) as inline fixed arrays
    (`[f32; 32]` etc.), coefficient designs built once in `new()`; factor changes only reset
    arrays/recompute coefficients — no allocation. The default `Factor::Off` path skips all
    resampler work;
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
- **Phase 0 hardening (2026-12-18, [[ADR-0011 Phase 0 DSP Correctness Hardening]]):**
  D1 sanitizes `input × input_gain` before the DC blocker and resets non-finite DC/band
  state; D1 finite guards cover envelope followers, transient processors, biquad filters,
  comb outputs and approach steps. D2 calls `CombFilter::invalidate_history()` once per comb
  when a 10 ms Web fade-out settles (O(1), ADR-0012). D6 gain ramps (`GainRamp`) are stack-resident fields, one shared ramp
  per gain, advanced per sample. D4's raw band reference is computed from stack `f32`s.
  No locks or heap paths added.
- **Phase 4 refactor (2026-12-20):** per-band values and state are paired in
  `src/dsp/band.rs` (`BandValues`, `BandState`, `ChannelProcessor::bands: [BandState; 3]`)
  and mono/stereo share one private `#[inline] finalize_sample` rule (Delta/Mix → output
  gain → finite guard → optional Safety Clip → ±2.0 clamp). `prepare_block` loops the
  bands with the same f32 multiplication order; `process_with_input_gain` loops the bands
  for shaping/gain/comb; the stereo path still advances the shared output-gain ramp once
  per frame. Golden hashes are unchanged and `tests/rt_alloc.rs` still reports zero
  allocations.
- **Phase 7 soft clip (2026-12-21, [[ADR-0013 Soft Clip Limiter Stage]]):** the four
  clip fields are converted to `ClipParams` once per block and the soft branch is
  memoryless with no tables/logs/`powf` per sample; no locks or heap paths added.
  `tests/rt_alloc.rs` exercises the soft path (including alternating clip configs).
- **Preset apply** (`Preset::apply`, P1) runs on the GUI host callback thread, not on the
  audio thread; it emits 56 balanced `ParamSetter` begin/set/end calls through host atomics.
- **Phase 8 global envelope shaping (2026-12-21, [[ADR-0014 Global Envelope Shaping]]):**
  `env_time_scale`, `env_slow_scale` and `env_curve` are snapshotted once per block (no
  declared smoothers; `process()` never steps one). `env_times` returns a stack `[f32; 4]`,
  and each follower derives its effective pole coefficients once per block in
  `update_coeffs`/`set_curve`. The per-sample `process` keeps the original single one-pole
  expression with no branch or added arithmetic (no `exp`/`powf`, no allocations/locks).
  `tests/rt_alloc.rs` sweeps the three values including `env_curve` 0.0/1.0.
- **Phase 9 stereo detection modes (2026-12-22, [[ADR-0015 Stereo Detection Modes]]):**
  `stereo_mode` (`IntParam`, snapshotted `.clamp(0, 2) as u8`) and `stereo_link`
  (`FloatParam / 100`, clamped/non-finite-guarded in the linked path) are read once per block
  with no declared smoothers and no heap state. Linked mode uses the preallocated
  `LinkedDetector` and `TransientProcessor::process_linked` (branch-only arithmetic plus the
  shared gain law); mid/side adds two inline encode (`0.5*(L±R)`) and decode (`M±S`) helpers
  around the existing channel paths. Mode/link changes are block-quantised; no locks or
  allocations. `tests/rt_alloc.rs` now has **3 tests**: the third sweeps `stereo_mode`
  0/1/2 plus invalid 3 and `stereo_link` 0/0.25/0.5/0.75/1.0 across both channels with zero
  allocations. `tests/rt_alloc.rs` now has **4 tests**: the fourth sweeps `oversample`
  0/1/2 plus invalid 3 across factor changes while toggling stereo modes/links/flags/Web,
  mixing stereo and mono, with zero allocations.
- **Phase 10 oversampling (2026-12-22, [[ADR-0016 Oversampling and Latency Reporting]]):**
  `oversample` is snapshotted per block as `u8`; factor changes reconfigure coefficients
  and reset fixed state in `prepare_block` with no allocation (comb capacity was reserved
  in `new()` / `activate()`, which is fallible and returns `false` from `activate` on
  allocation failure). `src/lib.rs` calls `ProcessContext::set_latency_samples` only when
  the reported latency changes (host callback, no locks/heap on the audio path; CLAP's
  wrapper schedules its GUI notification through the existing lock-free task queue).
  The editor reads only the shared atomic sample rate and `oversample` param value to
  display latency.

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

## RT-safety enforcement (verified)

The older `Spectral_Orgasm_MEMORY.md` claims `assert_no_alloc` is in dev-dependencies;
**current `Cargo.toml` contains no `assert_no_alloc`**. Enforcement instead lives in
`tests/rt_alloc.rs` (4 tests): a global tracking allocator counts allocations on the
test thread, warms up the processor, then asserts **zero allocations** across
`prepare_block` + per-sample processing while parameters, modes, solo/bypass masks,
gains (to mute and back), invalid inputs, Web reversals, split changes, the soft-clip
path, the stereo mode/link sweep (modes 0/1/2/3, links 0..1) and oversampling factor
changes (0/1/2/invalid 3) happen, while mixing stereo and mono.
`cargo test` runs it, and `.github/workflows/ci.yml` runs `cargo test` on Windows.

Limit: it exercises `SpectralProcessor`, **not** the nice-plug `Buffer` iteration / rtrb
push wrapper in `SpectralOrgasm::process()`. Allocation-freedom in the wrapper remains a
code-review convention. The bench loop is not allocation-checked; `rt_alloc.rs` is the
gate (see [[Testing Overview]]).

## Rules for contributors / agents

1. Never introduce `Mutex`, `Arc::get_mut`, `Vec::push`/`String` building, file/network I/O,
   or `println!`/`log` calls reachable from `process()`.
2. New audio→GUI data must go through the existing `rtrb` buffer (or a new SPSC `rtrb`
   ring) or an atomic — never a lock shared with the RT thread.
3. Buffers must be allocated in constructors/`activate()` (which runs off the RT path),
   not while processing.
4. Keep parameter smoothing (`SmoothingStyle` or a per-sample ramp like `GainRamp` /
   the 15 ms routing gate / 10 ms Web fade) on any new continuous parameter that the
   DSP reads per sample/block. Deliberately block-quantised controls such as the three
   envelope-shaping parameters (`env_time_scale`, `env_slow_scale`, `env_curve`),
   the stereo detection controls (`stereo_mode`, `stereo_link`) and `oversample` declare
   no smoother because `process()` reads `.value()` once per block and never steps one
   ([[ADR-0014 Global Envelope Shaping]], [[ADR-0015 Stereo Detection Modes]],
   [[ADR-0016 Oversampling and Latency Reporting]]).
5. If in doubt, see [[Audio Signal Flow]] for exactly which functions run per block vs.
   per sample.

## Related

[[Codebase Architecture]] · [[Audio Signal Flow]] · [[Spectrum Analyzer]] ·
[[ADR-0003 Lock-Free rtrb Analyzer Bridge]] · [[ADR-0015 Stereo Detection Modes]] ·
[[ADR-0016 Oversampling and Latency Reporting]]
