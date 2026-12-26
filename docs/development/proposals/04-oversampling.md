# 04 — Oversampling (proposal)

**Status:** implemented 2026-12-22 (Phase 10). **Branch:** `gui-neon`. **Scope:** one additive parameter and an optional oversampled per-channel chain. Default off; the current path stays bit-identical.

Summary: the plugin runs its whole per-sample chain at the host rate (`src/lib.rs:195-209`). Most of it is linear (biquad crossover, comb feedback, gain), so oversampling is not fixing a broken nonlinearity — it is a quality option for the few stages that generate wideband components: the envelope-driven gain modulation in `TransientProcessor`, the hard `±10` clamps in the transient shaper and comb feedback, and the optional safety clip. Proposal: a single enum-style `oversample` parameter (off / 2× / 4×), a two-stage halfband resampler around the per-channel chain, state preallocated in `activate()`, reported latency, and a test plan proving the off path did not move.

## 1. Problem

- **Transient gain path.** `TransientProcessor::process` multiplies each band by a gain derived from fast/slow envelopes (`src/dsp/transientshaper.rs:144-202`). Attack can be 0.1 ms (`src/params.rs:188`), ~4 samples at 44.1 kHz, so the gain slew is fast amplitude modulation whose sidebands can fold at the host rate.
- **Hard clamps.** Comb output is clamped to `±10` (`src/dsp/combfilter.rs:155-159`) and the transient output to `±10` (`src/dsp/transientshaper.rs:197-201`). Memoryless clippers; they engage only on hot signals (input gain to +24 dB, `src/params.rs:254-263`; feedback to 0.95, `src/dsp/combfilter.rs:93`) but then alias.
- **Comb delay glide.** Fractional delay is linear interpolation (`src/dsp/combfilter.rs:136-152`) with a gliding read position (`src/dsp/combfilter.rs:128-135`); modulation sidebands fold at the host rate.
- **Safety clip.** Optional hard clip to `±1` (`src/dsp/chain.rs:326-329`, default off `src/params.rs:248`) plus an unconditional `±2` clamp (`src/dsp/chain.rs:331`) — these must be inside any oversampled region to benefit.
- **Crossover.** Purely linear 4th-order Linkwitz-Riley (`src/dsp/crossover.rs:22-26`, `src/dsp/biquad.rs:204-210`); it cannot alias. A higher internal rate only improves its accuracy near Nyquist.
- Expectation management: because the chain is mostly linear, measured improvement may be modest. Measure (section 7) before implementing.

## 2. Current behaviour

- `activate()` stores `buffer_config.sample_rate` and propagates it to every block (`src/lib.rs:120-131` → `src/dsp/chain.rs:190-213`). No oversampling factor exists anywhere.
- `process()` builds one `ProcessingValues` per block (`src/lib.rs:143-193`), calls `prepare_block` once (`src/lib.rs:193`, `src/dsp/chain.rs:220-296`), then iterates samples one at a time (`src/lib.rs:195-209`); there are no block buffers.
- Per sample: input gain → DC blocker → LR4 3-band split → three transient shapers × band gain → three combs when `web_mode` → sum → dry/wet or delta → output gain → NaN guard → safety clip → `±2` clamp (`src/dsp/chain.rs:128-168`, `src/dsp/chain.rs:298-353`).
- Envelope coefficients derive from `sample_rate` in ms (`src/dsp/transientshaper.rs:29-36`); comb delays convert ms→samples against the current rate (`src/dsp/combfilter.rs:59-66`). Both already scale if handed a higher rate.
- Comb buffers are fixed at 19,201 samples (`src/dsp/combfilter.rs:4-8`), sized for 50 ms at 384 kHz; the delay clamps at 50 ms (`src/dsp/combfilter.rs:4`, `81`).
- No resampling dependency exists; `realfft` is analysis-only (`Cargo.toml:17`). No new dependency is proposed.

## 3. Proposed additive parameters

| Field | `#[id]` | Type | Options | Default |
|---|---|---|---|---|
| `oversample` | `"oversample"` | enum-style, 3 variants | `off`, `x2`, `x4` (0/1/2) | `off` |

- **API verified:** nice-plug 0.3 re-exports `Enum`/`EnumParam` (`vendor/nice-plug-0.3.0/src/prelude.rs:33`); `EnumParam::<T>::new(name, default)` maps to an `IntRange 0..variants-1` (`nice-plug-core-0.3.0/src/params/enums.rs:339-361`), and per-variant `#[id]`s exist for save stability (`nice-plug-core-0.3.0/src/params/enums.rs:46-57`).
- **Keep the DSP type-agnostic:** add `oversample: u8` to `ProcessingValues` (`src/dsp/chain.rs:13-62`), resolved per block in `src/lib.rs:143-191`. The DSP then does not depend on the param type; an `IntParam 0..=2` would work equally.
- No existing ID or range changes (`src/params.rs:15-146`); param count 41 → 42 (`src/params.rs:342`).
- **GUI:** widgets currently accept only `BoolParam`/`FloatParam` (`src/gui/widgets.rs:15, 422`) and controls are hard-coded (`src/gui/mod.rs:1216`), so an enum selector is follow-up work; until then the param is host-generic-UI only.

## 4. DSP sketch

**Placement.** Upsample at the top of `process_stereo_sample`/`process_mono_sample` (`src/dsp/chain.rs:298-353`), run the whole per-channel chain at L× (input gain through final clamp), then downsample. The dry signal for mix/delta is derived inside `ChannelProcessor` from the upsampled input (`src/dsp/chain.rs:129`), so dry and wet stay sample-aligned and no separate dry delay is needed. One up/down pair per channel.

**Filters.** Two cascaded halfband FIR stages, linear phase, Kaiser-windowed sinc, rate-independent coefficients computed once (`const` table or `activate()`):

- Stage A (2×): 65 taps (only ~16 non-zero taps per output phase), stopband target ≈80 dB, passband to ≈0.45·fs_host, stopband from ≈0.55·fs_host.
- Stage B (4× only): 33 taps, stopband target ≈70 dB at the 4× rate. Transition targets are estimates pending a design/measurement pass.
- 1× bypasses both: no delay, no state, no code path.

**Latency.** 65 taps → 16 host samples per direction; 33 taps → 4. Total **32 host samples at 2×**, **40 at 4×** (~0.67 / 0.83 ms at 48 kHz). Constant, reportable exactly.

**Per-band state.** Reconfigure one `ChannelProcessor` per channel for `fs·L` (`src/dsp/chain.rs:190-213`): frequencies stay Hz, envelope and comb times stay ms (`src/dsp/biquad.rs:36-38`, `src/dsp/transientshaper.rs:31-35`, `src/dsp/combfilter.rs:59-66`). Only the comb buffers must be sized from `ceil(0.05·fs·L)`: the fixed 19,200 budget (`src/dsp/combfilter.rs:5-8`) is exceeded by 4× at 192 kHz (needs 38,400) and would silently clamp 50 ms to 25 ms.

**CPU (estimates, 3.6 GHz, 44.1 kHz).** Baseline ≈466 ns/stereo sample (`docs/bench_baseline.md`) ≈2.1 % of one core. 2× ≈2.1× baseline (≈4.3 %), 4× ≈4.1× (≈8.6 %); resampling alone ≈10–15 ns (2×) / 20–30 ns (4×) per stereo sample.

**Memory (estimates).** Resampler history <1 kB/channel. Combs: 3 × (0.05·fs·L + 1) × 4 B per channel ≈112 kB/ch at 48 kHz/4×, ≈450 kB/ch at 192 kHz/4× (vs ~225 kB fixed today).

## 5. Real-time safety

- Preallocate tables and comb buffers in `activate()`, where the real rate is known (`src/lib.rs:120-131`); `process()` must allocate nothing (AGENTS.md §3; verified by `tests/rt_alloc.rs:108-193`).
- Fixed-size FIR arrays; a factor change only resets/truncates preallocated buffers. Comb `reset()` is `buffer.fill(0.0)` (`src/dsp/combfilter.rs:175-182`) — allocation-free but O(n), never call per sample.
- Denormals: `unsafe_flush_denormals` is already enabled (`Cargo.toml:14`) and biquads flush explicitly (`src/dsp/biquad.rs:124-134`). Mirror that in FIR accumulation; the comb buffer is not flushed today and relies on FTZ.
- All coefficient/table work stays in `prepare_block`/`activate`.

## 6. Preset compatibility

- Default `off` skips the new code, so golden hashes (`tests/golden_dsp.rs:278-300`) and `docs/bench_baseline.md` numbers are unchanged; bit-identical output is the acceptance gate.
- A new `ProcessingValues` field requires updating the literals in `tests/golden_dsp.rs:27-77` and `tests/rt_alloc.rs:56-106` (no hash change); `src/params.rs:342` becomes 42.
- Presets serialise only `Float`/`Bool` (`src/presets.rs:36-41`) from a hand-written list (`src/presets.rs:45-113`, `129-136`). Add an enum/int variant (e.g. `Enum(String)` holding the variant id) plus one `add_*` and one `apply_*` line. Old presets without the key keep the default because `apply` uses `if let Some(...)` (`src/presets.rs:130-136`).
- Host state is keyed by param ID; missing IDs resolve to the declared default. Latency is never reported today; it becomes non-zero only when oversampling is enabled.

## 7. Test plan

1. **Golden hashes:** off matrix unchanged, mono and web included; 2×/4× entries appended as new rows, never regenerating existing hashes.
2. **Aliasing:** 44.1 kHz, 65,536-point FFT; 6.3 kHz tone at −1 dBFS with `safety_clip` on, and web feedback 0.95 with input gain +12 dB; measure non-harmonic energy 20 Hz–20 kHz. Proposed gate ≥10 dB worst-spur improvement at 2×, ≥15 dB at 4× (tune after first measurement).
3. **Latency:** impulse, all gains 0 dB, transient 0 dB, web off; peak at the reported latency ±1 sample for 2×/4×, exactly 0 extra delay when off.
4. **RT allocation:** extend `tests/rt_alloc.rs` to toggle the factor between blocks; expect 0 allocations.
5. **CPU:** add 1×/2×/4× cases to `benches/dsp_benchmarks.rs`; compare against the ~466 ns baseline.
6. **State round-trip:** preset JSON for each variant, host save/load, and an old preset without the key (must load as `off`).
7. **Null tests:** off vs the pre-feature build must null to −∞; 1× vs 2× will not null (phase), so compare alias floor and LF residual instead.

## 8. Risks / open questions

- **Small benefit:** most of the chain is linear; oversampling may help only loud/web content. Measure first.
- **Pre-ringing:** linear-phase halfband smears transients, which is bad in a transient shaper. Minimum-phase IIR avoids pre-ringing but has frequency-dependent group delay and awkward latency reporting — unresolved.
- **Latency toggle:** CLAP requires deactivation to change latency (`vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs:437-449`, `1851-1857`), so switching can cause a brief host restart. Consider `.non_automatable()` (`nice-plug-core-0.3.0/src/params/enums.rs:396-402`) to keep it out of automation.
- **High-rate hosts:** 4× at 192 kHz means 768 kHz internal and ~450 kB/ch of combs; allocate from the real rate or cap the factor by host rate.
- **Comb character:** delays remain in ms, but the interpolator (`src/dsp/combfilter.rs:149`) and 20 ms glide (`src/dsp/combfilter.rs:11, 68-75`) behave slightly differently at L×; verify by impulse response and ear, not just hashes.
- **Passband ripple/droop** also applies to the dry signal when mix < 100 %, since mixing happens before downsampling.
- **Low-end CPU:** 4× may cost far more than the resampler; a 2× ceiling is a sensible first ship.
- **GUI integration unverified:** `src/gui/` hard-codes per-parameter controls, so an enum widget is a separate task.

## 9. Implementation notes (2026-12-22)

- **Parameter:** `oversample: IntParam` (`#[id = "oversample"]`, 0 Off / 1 2x / 2 4x, default 0, `.non_automatable()`); 56 -> **57 params** (44 float + 11 bool + 2 int). `PRESET_VERSION` stays 1; JSON writes an integer; old v1 files leave it at Off. ADR-0016 records the decision.
- **DSP:** `src/dsp/oversample.rs` implements two cascaded linear-phase half-band FIR stages (65 taps / 33 taps, Kaiser-windowed sinc, exact zero even taps, unity DC, 2x interpolation gain) with inline fixed ring states. `SpectralProcessor` runs the entirely unchanged internal chain at `fs * factor` (whole chain through the finalizer) and downsamples after. Off calls the original path directly and is bit-identical. Mono uses resampler channel 0; stereo modes 0/1/2 work at the internal rate.
- **Latency:** 32 host samples at 2x, 40 at 4x, 0 off. `SpectralOrgasm::process` calls `ProcessContext::set_latency_samples` only when the value changes; the editor shows the resolved latency. Factor changes reconfigure every rate-dependent block in `prepare_block` (allocation-free). Internal rate cap is 768 kHz (4x <= 192 kHz host, 2x <= 384 kHz); higher requests fall back to the next lower factor.
- **Comb buffers:** `CombFilter` now sizes its `Vec` from the real rate (`ceil(0.05 * fs) + 1`) and exposes fallible `ensure_capacity_for_rate`; `SpectralProcessor::new`/`update_sample_rate` reserve capacity for `max_internal_rate(host)` before any processing. `activate()` returns false if allocation fails. No allocation happens in `process`.
- **Measured gate (see `docs/oversampling_measurement.md`):** the literal 6.3 kHz probe is exactly 44.1/7 (aliases fold onto harmonics) and peak -1 dBFS never reaches the clip; the gate uses 6.173 kHz at -1 dBFS RMS. Results: safety-clip non-harmonic energy improvement **+17.04 dB (2x)** / **+29.76 dB (4x)**; Web feedback 0.95 +12 dB: **+15.59 dB (2x)** / **+25.95 dB (4x)**. Worst-spur margins also pass.
- **Ceiling deviation:** internal finalizer ceiling is **1.8** while oversampling; the host helper still clamps to **±2.0** after decimation. Without the internal margin the host-rate clamp re-introduced aliasing (Web gate fell to 5.65/6.65 dB); without the host clamp hostile inputs reached 2.68 > ±2.0. Off path is unchanged.
- **GUI:** reusable `segmented()` widget reused; Advanced body 90 -> 124 px with row 4 `OVERSAMPLING` (`OFF` / `2X` / `4X`) plus `Latency: N samples`; rows 1-3 keep positions.
- **Vendor patch:** third documented patch in `vendor/nice-plug-0.3.0/PATCHES.md` — CLAP `Task::LatencyChanged` now records `latency_changed` when deactivated instead of calling `host_latency.changed` outside `activate` (clap-validator failed 3 parameter tests without it). No dependency bump.
- **Tests/benches:** new `tests/dsp_oversampling.rs` (4 + 1 ignored measurement gate); `rt_alloc` fourth zero-allocation factor sweep; robustness matrices across factors; presets round-trip/absence; golden +80 cases (1160 total, 0 removals; separate commit). Bench 19 cases: `full_process_stereo_sample` **301.47 ns**, `oversample_2x` **674.27 ns (2.24x)** / `oversample_4x` **1331.03 ns (4.42x)** — ~6–8 % above the proposal ratio estimates (resampler cost ~71/125 ns stereo). Pre-ringing and host restart behaviour remain owner listening checks (`MANUAL_TESTS.md`).
- Stale references above were written against the 41-param tree; current line numbers differ. The proposal's `CombFilter::reset()` description (full buffer fill) is also stale — reset uses O(1) `invalidate_history()` (ADR-0012).
