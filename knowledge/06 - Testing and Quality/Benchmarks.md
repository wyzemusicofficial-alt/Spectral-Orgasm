---
title: Benchmarks
role: quality
verification: verified
verified_on: 2026-12-22
last_run: "2026-12-22 — 19 benchmark cases (Phase 10 adds oversample_2x 674.27 ns and oversample_4x 1331.03 ns); full stereo 301.47 ns, full chain 122.19 ns, block512 web toggle 167.29 µs"
daw_snapshot: "2026-11-11 — FL Studio monitor A/B: Spectral Orgasm 1.3 % / 150 µs vs kHs 0.7 % / 78 µs per block (buffer inferred 512 @ 44.1 kHz)"
sources: [benches/dsp_benchmarks.rs, Cargo.toml, target/criterion/, src/dsp/transientshaper.rs, src/dsp/combfilter.rs, src/dsp/chain.rs]
---

# Benchmarks

Criterion performance suite for the DSP hot path (verified against source 2026-12-18).

## Setup (verified)

- Harness: `benches/dsp_benchmarks.rs`, registered in `Cargo.toml`
  (`[[bench]] name = "dsp_benchmarks", harness = false`), dev-dep `criterion 0.8.2`.
- Run with `cargo bench` (or `cargo bench --bench dsp_benchmarks`).
- 7 bench functions → **19 measured cases** (the original 7, including full-process web-off
  and web-on variants, plus 6 Phase 0 corrected-path cases: `mix50`, `delta`, `mix0`,
  `gain_muted`, `gain_ramp`, `block512_web_toggle`, the Phase 7
  `full_process_stereo_sample_soft_clip`, Phase 8's
  `transient_shaper_process_sample_curve1`, Phase 9's
  `full_process_stereo_sample_linked_100` / `full_process_stereo_sample_mid_side`, and
  Phase 10's `full_process_stereo_sample_oversample_2x` / `..._oversample_4x`).
  ~3 s warm-up + ~5 s sampling each; whole run ≈ 1 min after compile.
- Bench machine: Intel Core i9-10850K @ 3.60 GHz, Windows (10.0.26300), `rustc 1.99.1`
  (x86_64-pc-windows-msvc), benches configured at 44.1 kHz.

## Latest full run — 2026-12-22 (19 cases, after Phase 10)

Criterion slope estimates (`time:` line value, criterion `slope.point_estimate`), same
machine/setup, 44.1 kHz:

| Bench | This run | Notes |
|---|---:|---|
| `transient_shaper_process_sample` | **9.61 ns** | micro |
| `transient_shaper_process_sample_curve1` | **9.67 ns** | micro |
| `transient_shaper_process_sample_param_change` | **31.73 ns** | micro (cache miss) |
| `crossover_process_sample` | **30.94 ns** | micro |
| `comb_filter_process_sample` | **2.79 ns** | micro |
| `full_processing_chain` | **122.19 ns** | 1 channel |
| `full_process_stereo_sample` | **301.47 ns** | baseline |
| `full_process_stereo_sample_web` | **325.50 ns** | |
| `full_process_stereo_sample_mix50` | **301.49 ns** | |
| `full_process_stereo_sample_delta` | **300.45 ns** | |
| `full_process_stereo_sample_mix0` | **302.02 ns** | |
| `full_process_stereo_sample_gain_muted` | **103.71 ns** | |
| `full_process_stereo_sample_soft_clip` | **300.98 ns** | |
| `full_process_stereo_sample_gain_ramp` | **143.11 ns** | |
| `full_process_stereo_block512_web_toggle` | **167.29 µs** | per 512-frame block |
| `full_process_stereo_sample_linked_100` | **437.84 ns** | Phase 9 |
| `full_process_stereo_sample_mid_side` | **205.48 ns** | Phase 9 (L == R so S == 0) |
| `full_process_stereo_sample_oversample_2x` (new) | **674.27 ns** | **2.24×** baseline; +71 ns over 2× internal chain |
| `full_process_stereo_sample_oversample_4x` (new) | **1331.03 ns** | **4.42×** baseline; +125 ns over 4× internal chain |

Phase 10 cost note: proposal estimates were 2.1× / 4.1× baseline and 10–30 ns resampler
alone; measured totals are 6–8 % above the ratio estimates because the scalar polyphase
loops cost ~71/125 ns per stereo host sample. Default Off pays zero resampler work. The
17 non-oversampling cases shifted only 1–4 % vs the Phase 9 run (noise); interactive FL
Studio checks for Phase 10 are **UNVERIFIED** (`MANUAL_TESTS.md`).

## Previous full run — 2026-12-22 (17 cases, after Phase 9)

Criterion slope estimates (95 % CI; the `time:` line value) on the same machine/setup:

| Bench | Mean | vs 2026-12-21 |
|---|---:|---:|
| `transient_shaper_process_sample` | **9.84 ns** | −8.0 % |
| `transient_shaper_process_sample_curve1` | **9.93 ns** | −7.3 % |
| `transient_shaper_process_sample_param_change` | **31.44 ns** | −8.3 % |
| `crossover_process_sample` | **31.36 ns** | −8.1 % |
| `comb_filter_process_sample` | **2.81 ns** | −6.9 % |
| `full_processing_chain` | **123.14 ns** | −1.7 % |
| `full_process_stereo_sample` | **295.87 ns** | −5.0 % |
| `full_process_stereo_sample_web` | **322.73 ns** | −1.8 % |
| `full_process_stereo_sample_mix50` | **298.47 ns** | −2.4 % |
| `full_process_stereo_sample_delta` | **297.44 ns** | −1.8 % |
| `full_process_stereo_sample_mix0` | **295.96 ns** | −4.2 % |
| `full_process_stereo_sample_gain_muted` | **99.84 ns** | −10.3 % |
| `full_process_stereo_sample_soft_clip` | **300.31 ns** | −5.6 % |
| `full_process_stereo_sample_gain_ramp` | **138.98 ns** | −7.2 % |
| `full_process_stereo_block512_web_toggle` | **166.40 µs** | −3.0 % |
| `full_process_stereo_sample_linked_100` (new) | **436.34 ns** | — (vs independent in-run: +47.5 %) |
| `full_process_stereo_sample_mid_side` (new) | **203.63 ns** | — (vs independent in-run: −31.2 %) |

Everything drifted down ~2–10 % uniformly relative to 2026-12-21 (including unchanged
micro-benches), so the shift is machine/thermal state rather than a Phase 9 speedup.
Phase 9 cost report vs the 452.10 ns 2026-12-15 baseline: **linked_100 436.34 ns (−3.5 %)**,
**mid_side 203.63 ns (−55.0 %)**, **independent 295.87 ns (−34.6 %)**.

Caveats (verified from `benches/dsp_benchmarks.rs`):
- Linked mode adds one extra 3-band crossover split + 6 follower updates per stereo sample;
  the +47.5 % vs same-run independent (436.34 vs 295.87 ns) is the measured cost of shared
  detection, in line with the proposal's +30–40 % estimate on the detection portion.
- `full_process_stereo_sample_mid_side` passes `0.5` for both L and R, so `S == 0` and the
  right axis takes the shaper's silence fast path. 203.63 ns measures the mid-dominant path
  (plus M/S encode/decode) — it is **not** the cost of a decorrelated stereo signal (see
  [[Known Bugs and Technical Debt]] #11).

## Previous full run — 2026-12-21 (15 cases, after Phase 8)

Criterion means (95 % CI) on the same machine/setup after the block-rate envelope-coefficient
change:

| Bench | Mean | vs 2026-12-18 |
|---|---:|---:|
| `transient_shaper_process_sample` | **10.700 ns** | +6.8 % |
| `transient_shaper_process_sample_curve1` (new) | **10.712 ns** | — (vs curve 0: +0.1 %) |
| `transient_shaper_process_sample_param_change` | **34.298 ns** | +8.2 % |
| `crossover_process_sample` | **34.106 ns** | +9.6 % |
| `comb_filter_process_sample` | **3.0198 ns** | +10.9 % |
| `full_processing_chain` | **125.31 ns** | +2.4 % |
| `full_process_stereo_sample` | **311.49 ns** | +4.3 % |
| `full_process_stereo_sample_web` | **328.56 ns** | +3.5 % |
| `full_process_stereo_sample_mix50` | **305.82 ns** | +2.6 % |
| `full_process_stereo_sample_delta` | **302.92 ns** | +1.6 % |
| `full_process_stereo_sample_mix0` | **308.99 ns** | +3.5 % |
| `full_process_stereo_sample_gain_muted` | **111.36 ns** | +8.7 % |
| `full_process_stereo_sample_soft_clip` | **318.05 ns** | vs hard in-run: +2.1 % |
| `full_process_stereo_sample_gain_ramp` | **149.74 ns** | +9.3 % |
| `full_process_stereo_block512_web_toggle` | **171.50 µs** | +2.7 % |

All cases drifted up ~2–11 % uniformly relative to 2026-12-18, including the unchanged
shaper/comb micro-benches, so treat the shift as machine/thermal state rather than a
Phase 8 regression; `curve1` matches the exponential follower within noise (10.712 vs
10.700 ns) because the effective coefficients are precomputed at block rate. A separate
Phase 7 subset earlier on 2026-12-21 measured hard 307.89 ns vs soft 301.98 ns.

## Current baseline — 2026-12-18 (after Phase 0 DSP correctness)

**2026-12-21 Phase 7 subset rerun** (`full_process_stereo_sample` family): hard/default
`full_process_stereo_sample` **307.89 ns**, new `full_process_stereo_sample_soft_clip`
**301.98 ns** (criterion means) - the memoryless soft-knee branch adds no measurable cost
(within noise; < 1 % vs the 2026-12-18 baseline below). The full 14-case rerun and DAW
capacity planning still use the 2026-12-18 table below.

Same machine and setup. Phase 0 adds D1 finite guards in every biquad, D5's low-band
all-pass, D4 raw-band reference, D2 Web fade/clear and D6 shared gain ramps. Criterion
means (95 % CI):

| Bench | 2026-12-15 | **2026-12-18** | Delta |
|---|---:|---:|---:|
| `transient_shaper_process_sample` | 8.9505 ns | **10.017 ns** | +11.9 % |
| `transient_shaper_process_sample_param_change` | 29.938 ns | **31.711 ns** | +5.9 % |
| `crossover_process_sample` | 15.548 ns | **31.107 ns** | +100.1 % |
| `comb_filter_process_sample` | 2.4959 ns | **2.7230 ns** | +9.1 % |
| `full_processing_chain` | 168.94 ns | **122.39 ns** | −27.6 % |
| `full_process_stereo_sample` | 452.10 ns | **298.59 ns** | −34.0 % |
| `full_process_stereo_sample_web` | 470.70 ns | **317.53 ns** | −32.5 % |

New corrected-path cases: `full_process_stereo_sample_mix50` **298.16 ns**,
`full_process_stereo_sample_delta` **298.19 ns**, `full_process_stereo_sample_mix0`
**298.47 ns**, `full_process_stereo_sample_gain_muted` **102.47 ns**,
`full_process_stereo_sample_gain_ramp` **136.98 ns**,
`full_process_stereo_block512_web_toggle` **166.99 µs per 512-frame block**
(≈326 ns/sample).

Investigation: a temporary worktree at baseline `08712a7` re-run on the same machine
reproduced the old numbers (shaper 8.93 ns, crossover 15.46 ns, comb 2.43 ns, full
stereo 454.01 ns), so the deltas are real code changes, not thermal noise. The isolated
biquad-heavy crossover micro-bench doubles (extra all-pass + per-sample finite guards),
the shaper/comb micro-benches rise slightly, while the end-to-end chain is ~33 % faster
despite doing more work; golden/T1–T9 confirm no functional shortcut. Full gate record
in `docs/bench_after.md`.

Earlier 2026-12-15 run (seven cases): `docs/bench_after.md` §"Re-run after per-band solo/bypass".

## Previous baseline — 2026-12-12 (after B1 comb interpolation)

Full numbers and deltas: `docs/bench_baseline.md` §"After B1". Summary on the same
i9-10850K/44.1 kHz setup:

| Bench | Time | Notes |
|---|---|---|
| `comb_filter_process_sample` | **2.69 ns** | fractional delay (5 ms = 220.5 samples) + glide check; was 2.15 ns with integer delay |
| `full_process_stereo_sample` | **466 ns** | full chain, web off |
| `full_process_stereo_sample_web` | **492 ns** | full chain, web on (6 interpolated combs); no measurable regression |

The older 2026-11-10 numbers below are kept for history; they were taken in a different
machine state and before the golden/RT safety nets.

## Baseline — 2026-11-10 (corrected methodology)

All dB arguments now pass through `black_box`, so `db_to_gain`'s `powf` can no longer be
constant-folded (see "Methodology fix" below).

| Bench | Time (criterion estimate) | Notes |
|---|---|---|
| `transient_shaper_process_sample` | **9.81 ns** | one shaper, steady params ⇒ gain cache hit, no `powf` |
| `transient_shaper_process_sample_param_change` | **31.84 ns** | worst case: dB flips every call ⇒ cache miss ⇒ 2 `powf` ⇒ **+22 ns** conversion cost |
| `crossover_process_sample` | **17.02 ns** | one `ThreeBandCrossover::process` (8 biquads) |
| `comb_filter_process_sample` | **1.80 ns** | one `CombFilter::process` |
| `full_processing_chain` | **174.1 ns** | crossover + 3 shapers, **one channel**, no DC/output/combs |
| `full_process_stereo_sample` | **463.1 ns** | full `process_stereo_sample`: 2 channels, DC blocker on, web off |
| `full_process_stereo_sample_web` | **484.3 ns** | same, web mode on (6 combs) |

Values are the `time:` line criterion printed (mean estimate, 95 % CI in the log). The
medians in `target/criterion/*/new/estimates.json` are marginally lower (9.57 / 31.36 /
16.53 / 1.75 / 172.1 / 462.0 / 477.4 ns) — same run, different estimator; use one
consistently when comparing sessions.

Interpretation (derived):

- **The gain cache saves real work in production.** The converter costs ≈ 22 ns per
  shaper call (31.84 − 9.81). A stereo frame runs 6 shaper calls, so the pre-2026-11-10
  always-`powf` code paid ≈ 6 × 22 ≈ **132 ns per stereo sample**. Against the 463 ns
  full-process measurement that is ≈ 28 % of the chain — i.e. the caching change plausibly
  cut real per-sample cost by ≈ 20 % (≈ 595 ns ⇒ 463 ns). *This is arithmetic on bench
  deltas, not a direct before/after measurement of the old code.*
- **Comb filters are cheap**: 1.8 ns each standalone; the web-on variant costs ≈ 21 ns
  more than web-off per stereo frame (6 combs + cache pressure).
- `full_processing_chain` (174 ns, one channel) is much larger than the sum of its
  isolated parts (17 + 3×9.8 ≈ 47 ns) — isolated micro-benches understate in-chain cost
  (branch/envelope-state behaviour differs). Prefer `full_process_stereo_sample` for
  capacity planning.

### Headroom (derived)

At 44.1 kHz one sample lasts 22.7 µs. 463 ns / 22.7 µs ≈ **2.0 %** of one core for a
stereo instance (web on: 484 ns ≈ 2.1 %); ≈ 2.2 % at 48 kHz. Excludes `prepare_block`,
the 47-param snapshot per block, and the rtrb push - all per-block, normally well under
a microsecond. The owner's in-DAW reading below is **lower** (1.3 %), so treat the bench
as a conservative upper bound (it also runs with the DC blocker enabled).

## DAW observation — 2026-11-11 (owner-supplied A/B, directional)

Two FL Studio "Plugin performance monitor" screenshots from the **same project**, one per
plugin, with the other plugin bypassed in each (`Time 0`). Raw values as displayed:

| Snapshot | Plugin | % | Time | Peak | Total |
|---|---|---|---|---|---|
| A | **Spectral Orgasm** (3-band) | **1.3** | **150** | 2887 | 0.7 s |
| A | kHs Transient Shaper (bypassed) | 0.0 | 0 | 244 | 77125 |
| B | kHs Transient Shaper (single-band) | **0.7** | **78** | 244 | 0.2 s |
| B | Spectral Orgasm (bypassed) | 0.0 | 0 | 2887 | 0.9 s |

**Ratio: ≈ 1.86× in `%`, ≈ 1.92× in `Time`.** (An earlier 2026-11-10 snapshot in a
different session showed 0.5 % vs 1.0 % — same ≈ 2× ratio, different absolute values.)

Derived (not recorded by the owner):

- **Buffer size ≈ 512 samples @ 44.1 kHz.** If the monitor's `%` is `Time` divided by the
  buffer period, 150 µs / 1.3 % ⇒ ≈ 11.5 ms ⇒ 11.61 ms for 512 samples @ 44.1 kHz; the kHs
  row independently gives 78 µs / 11.61 ms = 0.67 % ≈ the displayed 0.7 %. FL's default is
  512 @ 44.1 kHz, so this is very likely the setting — *confirm in Options → Audio settings
  before citing.*
- **Cross-check vs the bench:** 463 ns × 512 samples = 237 µs/block (≈ 2.0 %) — the DAW
  reports 150 µs (1.3 %), i.e. ~37 % lower. The bench enables the DC blocker (stock state
  has it off), runs a tight criterion loop, and passes `black_box(&vals)`; clock/turbo and
  host FTZ state also differ. Direction and magnitude agree; **do not compare the two
  absolute numbers directly.**
- **`Peak` is not understood:** SO shows 2887 vs kHs 244, and it does not track `Time`, so
  it is probably a startup / editor-open spike rather than steady state — unverified, do
  not quote.

Reading: ~1.9× a single-band transient shaper. Expected from the architecture — 3 bands
means 6 envelope followers and 3 shaper stages (vs 2 followers / 1 stage), on top of
the crossover biquads (pre-Phase-0 count: 8; D5 adds one low-band all-pass biquad) plus
input/output gain, mix and clamp stages
([[Audio Signal Flow]]). Features that could add cost are **off by default** (`web_mode`,
`delta`, `safety_clip`, `dc_blocker` in `src/params.rs`), so this figure is the bare
3-band core. The one analyzer-related cost that *is* always paid is the lock-free `rtrb`
push per sample in `src/lib.rs` — small, but it runs with the editor closed too.

## Methodology fix — 2026-11-10 (resolved)

The original benches passed **literal** dB values (`process(input, 6.0, -3.0)`), letting
the optimizer constant-fold `db_to_gain`'s `powf`; the per-sample conversion was never
measured, and the pre-fix "before/after" comparison was therefore inconclusive (the cache
change appeared slower in a path where the conversion was free). Fixed by routing every
dB argument through `black_box` in `benches/dsp_benchmarks.rs`, and by adding the
`*_param_change` variant that forces a cache miss. Tracked as
[[Known Bugs and Technical Debt]] #13 (now fixed) / #11 (partially closed).

Historical pre-fix numbers are preserved only for context — **do not compare them with the
table above**: shaper 7.35 ns / chain 167 ns were measured with folded conversions.

## The benches (verified from code)

| Bench | What it measures | Input |
|---|---|---|
| `transient_shaper_process_sample` | one `TransientProcessor::process` | black-boxed 0.5, attack 6 dB, sustain −3 dB; envelope times 5/50 ms via legacy `set_times` (curve 0) |
| `transient_shaper_process_sample_curve1` | same with `set_curve(1.0)` | linear-slew follower with precomputed curve-1 pole coefficients |
| `transient_shaper_process_sample_param_change` | same, but dB alternates each call (cache miss) | attack 6/3 dB, sustain −3/−1.5 dB |
| `crossover_process_sample` | one `ThreeBandCrossover::process` | 0.5 @ 44.1 kHz, 200/4000 Hz |
| `comb_filter_process_sample` | one `CombFilter::process` | 0.5, 5 ms delay, fb 0.5, mix 1.0 |
| `full_processing_chain` | crossover + three shapers (one channel) | 0.5; 6/3/9 dB attack |
| `full_process_stereo_sample` / `…_web` | `SpectralProcessor::process_stereo_sample` (both channels) | params via `bench_values()`: 200/4000 Hz, DC on, mix 100 %, web off/on |
| `full_process_stereo_sample_mix50`, `._mix0`, `._delta` | same full path | Mix 50 %, Mix 0 %, or Delta |
| `full_process_stereo_sample_gain_muted` | same full path with zero linear input/output gain | true-mute D6 path |
| `full_process_stereo_sample_gain_ramp` | same full path, targets reversed every 441 samples | active 10 ms `GainRamp` both directions, amortized `prepare_block` |
| `full_process_stereo_sample_soft_clip` | same full path with `safety_clip` + `clip_soft` on | soft-knee branch (threshold/knee/ceiling set in bench) |
| `full_process_stereo_sample_linked_100` | same full path with `stereo_mode = 1`, `stereo_link = 1.0` | linked detection: shared mid crossover + 6 mid followers, envelope blend at 100 % |
| `full_process_stereo_sample_mid_side` | same full path with `stereo_mode = 2` | M/S encode/decode; bench feeds L == R = 0.5, so `S == 0` (mid-axis path only) |
| `full_process_stereo_sample_oversample_2x` | same full path with `oversample = 1` | full chain at 88.2 kHz internal + half-band stage A up/down (latency 32 host samples) |
| `full_process_stereo_sample_oversample_4x` | same full path with `oversample = 2` | full chain at 176.4 kHz internal + stage B up/down (latency 40 host samples) |
| `full_process_stereo_block512_web_toggle` | 512-frame block × 512 samples, Web toggles every block | 10 ms fade both directions + one-time comb clear; reports µs per block |

Notes (verified):
- All benches are **per-sample** micro-benches at 44.1 kHz — no block-level or wall-clock
  CPU% measurement.
- `full_process_stereo_sample` excludes `prepare_block` (per-block coefficient/timing
  updates) and the rtrb push.
- The full-process bench passes `black_box(&vals)` — a deliberately opaque reference; this
  may add minor load overhead (conservative, i.e. not faster than reality).
- Shapers are configured with the **legacy `set_times` helper**, not the per-band
  multiplier path used at runtime (mismatch documented in [[Envelope Follower]]).

## Known coverage gaps (still open — proposal)

- No block-level CPU% / amortized `prepare_block` + param-snapshot measurement.
- No **controlled, repeated** in-DAW A/B: one same-project snapshot pair exists
  (2026-11-11) but not a multi-run average with documented buffer size/sample rate.
- No test that asserts RT-safety (allocation/lock freedom) during the bench loop.
- The always-on rtrb analyzer push (`src/lib.rs`, one push per sample even with the editor
  closed) has no isolated micro-bench — candidate if CPU ever matters.

## Interpreting results (guidance)

- Compare only runs on the same machine/profile; criterion baselines live in
  `target/criterion` (gitignored — per-machine).
- Criterion's `change:` is meaningful only against a previous run on the same machine
  state. Run-to-run variation here is ±5–10 % (visible on unchanged benches), so treat
  small deltas as noise — the historical +67 % flag from an older saved baseline was
  cross-session and not usable.
- Prefer `full_process_stereo_sample` when reasoning about real plugin cost;
  per-block benches (`crossover_process_sample`, `transient_shaper_process_sample`)
  describe components only.

## Related

[[Testing Overview]] · [[DSP Research Index]] · [[Development Workflow]] ·
[[Known Bugs and Technical Debt]] #11 / #13
