---
title: Project Status
role: status
verification: verified
verified_on: 2026-12-22
sources: [Cargo.toml, src/lib.rs, src/params.rs, src/dsp/, src/dsp/band.rs, src/dsp/chain.rs, src/dsp/transientshaper.rs, src/gui/, src/gui/settings.rs, src/gui/widgets/toggles.rs, src/presets/, tests/, target/release/, target/bundled/, benches/dsp_benchmarks.rs]
---

# Project Status

Snapshot of what exists in the repository, verified against source on **2026-12-22**.
Update this note whenever the implementation meaningfully changes.

> **Per-band Pump - 2026-12-25 (branch `feature/band-pump`, not pushed).** Three new parameters
> (60 total, default off and bit-identical), factory presets rebuilt around them
> ([[ADR-0022 Per-Band Pump]]). Listening check **UNVERIFIED**.

> **Band parameter view - 2026-12-25 (branch `arch/band-view`, not pushed).**
> `params.bands()` groups the per-band parameters ([[ADR-0021 Band Parameter View]]). FL Studio
> check of this build **UNVERIFIED**.

> **Preset library module and list scrolling - 2026-12-25 (branch `arch/preset-library`, not
> pushed).** `PresetLibrary` replaces the preset manager and its lock
> ([[ADR-0020 Preset Library Module]]); the preset list scrolls. FL Studio check of this build
> **UNVERIFIED**.

> **Preset mapping from the parameter map - 2026-12-24 (branch `arch/deepening`, not
> pushed).** Save/load walk `param_map()` ([[ADR-0019 Preset Mapping From The Parameter Map]]).
> `cargo test`: 133 passed / 0 failed / 6 ignored. FL Studio check of this build
> **UNVERIFIED**.

> **Block snapshot module - 2026-12-24 (branch `arch/deepening`, not pushed).** The
> parameter-to-DSP translation moved from `process()` to `src/snapshot.rs`
> ([[ADR-0018 Block Snapshot Module]]); no behaviour change in the pinned renders.
> `cargo test`: 128 passed / 0 failed / 5 ignored. Owner report, 2026-12-24: tried the new build, "working perfectly fine" (individual checklist items not specified).

> **Drag-to-resize smoothing - 2026-12-22 (commit `7565ba9` on `gui-neon`).** New
> `src/gui/resize.rs`: window size drives the zoom, fixed-size page, corner grip rewritten
> ([[ADR-0017 Window-Derived GUI Scale]]). `cargo test`: 121 passed / 0 failed / 4 ignored;
> bundle rebuilt. FL Studio check **UNVERIFIED** (`MANUAL_TESTS.md`).

> **Phase 0 DSP correctness - 2026-12-18 (branch `gui-neon`, owner SOUND A / PRESET P1 /
> GAIN M).** D1 invalid/overflow recovery, D2 10 ms Web fade + one-time comb buffer clear,
> D3 deterministic P1 preset recall (47 balanced gestures), D5 low-band all-pass for a flat
> neutral three-band sum, D4 phase-matched Mix/Delta reference (ordered raw band sum), and
> D6 true mute at the exact −24 dB In/Out minimum (`-inf`) with a shared 10 ms linear gain
> ramp. Parameters stay **47 (37 float + 10 bool)**; no GUI layout change. Golden was
> regenerated in a dedicated commit: 704 non-silence hashes changed, 176 silence hashes
> identical (880 cases); `tests/dsp_correctness.rs` adds 23 passing tests + 1 ignored
> release sweep; `tests/rt_alloc.rs` has 2 zero-allocation tests. `cargo test` at the
> Phase 0 commit: **71 passed / 0 failed / 3 ignored** (current tree: 77 passed, see
> below). See [[ADR-0011 Phase 0 DSP Correctness Hardening]] and
> `docs/hardening/HANDOFF_PHASE0.md`.
>
> **Manual release gate (owner, 2026-12-19):** FL Studio testing **PASSED** for tested
> build `3b7e950` / VST3 bundle `2026-12-19T11:02:32Z` — FL Studio 26.2.1 [64-bit],
> Windows 11, VST3, 44.1 & 48 kHz, 2048-sample buffer; lifecycle, scale/resize, Web,
> protection, mono/stereo, Phase 0 gain/mix/crossover, solo/bypass, presets/state,
> automation and reopened project all passed with no clicks/dropouts/stale echoes/crashes.
> Full record and unverified items (CLAP, 384 kHz, 64/512 buffers, 96 kHz step, §7 hostile
> host input, post-test editor badge) are in `MANUAL_TESTS.md`. The `55faeac` /
> bundle `12:15:39Z` delta retest is superseded by the 2026-12-20 manual retest of the
> latest bundle (VST3 + CLAP PASS, see below).

> **Post-Phase-0 review fixes - 2026-12-19 (branch `gui-neon`).** `docs/overview/` findings
> addressed: Web-off history invalidation is now O(1) via `CombFilter::valid_len` /
> `invalidate_history()` ([[ADR-0012 O(1) Comb History Invalidation]]; golden byte-identical,
> bit-identical to fresh zeroed comb at 44.1/48/96/384 kHz); Input/Output gain badges show
> `-inf` at minimum via shared `format_gain_db`; slider track click jumps to pointer; CI now
> checks `cargo fmt --all -- --check` on `main`, `hardening` and `gui-neon`. Source formatted
> in a dedicated commit. `cargo test`: **77 passed / 0 failed / 3 ignored**; clippy
> `-D warnings` and `cargo fmt --all -- --check` pass; bundle rebuilt
> `2026-12-19T12:15:39Z` (7,743,488 B; clap-validator 33/0/0/11). Current bundle rebuilt
> again 2026-12-20 for the import-crash fix (that fix's IMPORT retest is PASS; the earlier
> post-review delta retest is superseded by the 2026-12-20 PASS on the latest bundle).
>
> **Overview review bookkeeping - 2026-12-20.** The `docs/overview/` review reports and
> `REMEDIATION_PLAN.md` are tracked in git. Baseline re-verified on this tree:
> `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` clean,
> `cargo test`: **77 passed / 0 failed / 3 ignored**.
>
> **Remediation Phase 3 - 2026-12-20.** `tests/dsp_correctness.rs` split into six
> topic-focused integration test binaries (`tests/dsp_recovery.rs`,
> `dsp_web_transitions.rs`, `dsp_crossover_sum.rs`, `dsp_gain_ramp.rs`,
> `dsp_block_invariance.rs`, `dsp_automation.rs`) plus shared helpers in
> `tests/common/mod.rs`. Test names unchanged: 24 tests (23 pass + 1 ignored `full_sweep`);
> `cargo test`: **77 passed / 0 failed / 3 ignored**; fmt and clippy clean; golden hashes
> untouched.
>
> **Remediation Phase 4 - 2026-12-20.** Per-band values and state are paired in
> `src/dsp/band.rs` (`BANDS`/`LOW`/`MID`/`HIGH`, `CombParams`, `BandValues`, `BandState`).
> `ProcessingValues.bands: [BandValues; 3]` replaces the flat 3×(attack/sustain/gain),
> 12-mult and 3-comb fields; `ChannelProcessor.bands: [BandState; 3]` replaces the six
> flat trans/comb fields, and `apply_block` loops the bands with the same f32
> multiplication order and comb-setter order. Mono and stereo share one private `#[inline]
> finalize_sample` rule (Delta/Mix → output gain → finite guard → Safety Clip → ±2.0 clamp),
> with `output_gain_ramp.next()` still called once per frame. `chain.rs` dropped from
> 876 to **719 lines**; **golden hashes are byte-identical** (`git diff --
> tests/golden/hashes.golden` empty). `cargo test`: **77 passed / 0 failed / 3 ignored**;
> `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all -- --check`,
> `cargo bench --no-run`, `cargo test --test rt_alloc` (zero allocations) and the release
> `full_sweep` all pass. Bundle rebuilt `2026-12-20T11:32:14Z` (7,775,232 B).
>
> **Remediation Phase 5 - 2026-12-20.** GUI section state moved out of
> `src/gui/mod.rs` (1,361 → 768 lines): `src/gui/preset_bar.rs` owns `PresetBarState`
> (manager, cached list, dropdown, selection, save name, editor window handle, pending
> import) and draws the strip via `PresetBarState::show`; `src/gui/scale_menu.rs` owns
> `ScaleMenuState` (open flag + persisted default scale) and draws the GUI-scale menu.
> `src/gui/widgets.rs` split into `src/gui/widgets/` (`mod.rs`, `knob.rs`, `slider.rs`,
> `toggles.rs`, `badge.rs`, `band_card.rs`; each < 500 lines, public items re-exported
> from `mod.rs`, tests moved beside their code with names unchanged). Behaviour unchanged
> (background import thread from `c851559` kept); `cargo test`: **77 passed / 0 failed /
> 3 ignored**; fmt and clippy clean; golden hashes untouched.
>
> **Artifact sync - 2026-12-20 23:06.** Installed copies in
> `C:\Program Files\Common Files\CLAP\Spectral Orgasm.clap` and
> `C:\Program Files\Common Files\VST3\Spectral Orgasm.vst3\Spectral Orgasm.vst3` were
> refreshed to the 22:32:14 repo DLL (`1B1ED22F2BB91317…`, 7,775,232 B);
> `installer_output/Spectral Orgasm Setup.exe` was rebuilt (4,237,070 B, 23:05:38) and the
> `.zip` refreshed with it. Manual FL Studio 26 retest of this refactor build: **PASS** for
> both VST3 and CLAP — both work with no issues, including preset IMPORT.
>
> **Remediation Phase 6 - 2026-12-21.** UI polish + runtime verification: every painted
> control (knob, value pill, slider, mini toggle, `toggle_in`, accordion header) now has
> an instant pointer-down paint state one step darker/more saturated than hover (no
> animation, no geometry/hit-area change). Preview-harness runtime checks
> (`MANUAL_TESTS.md`) confirmed the gain `-inf` badge, slider click/drag/double-click,
> 200 % zoom + ScrollArea reaching the footer, and hover/pressed/disabled visuals at
> 100 %/150 %, and found two defects that are fixed here: long preset names now ellipsize
> inside the dropdown/list (`theme::paint_text_truncated`) instead of spilling over
> neighbouring controls, and the scroll bar is now solid so it reserves a gutter instead
> of covering the footer version / IMPORT edge when a host clamps the window height.
> `cargo fmt` and clippy clean; `cargo test`: **77 passed / 0 failed / 3 ignored**; golden
> hashes untouched. Bundle rebuilt `2026-12-21T03:20:28Z` (7,764,208 B; CLAP and VST3
> byte-identical, SHA-256 `C78B8B874F3764E3…`). Interactive FL Studio pass on this build
> remains **UNVERIFIED** (owner).
>
> **Remediation Phase 7 - 2026-12-21 (Proposal 03 soft clip/limiter).** Opt-in memoryless
> soft-knee safety clip behind `safety_clip`: 4 new params (`clip_soft` bool default false;
> `clip_threshold` −36…0 dBFS, `clip_knee` 0…12 dB, `clip_ceiling` −36…0 dBFS, all default
> 0.0, linear 5 ms smoothing) → **51 parameters (40 float + 11 bool)**. `ClipParams::from_db`
> snapshots per block; `safety_clip_sample` in `finalize_sample` keeps the old hard clamp
> bit-exact when `clip_soft` is off / knee 0 / `ceiling <= lo`, soft branch passes samples
> ≤ `lo` through unchanged and saturates monotonically to `ceiling` with one division
> (no per-sample `powf`/logs/tables, allocation-free/lock-free). GUI Advanced body grows
> 24 → 64 px: row 1 keeps SAFETY CLIP + DC BLOCKER positions; row 2 adds SOFT CLIP and
> Threshold/Knee/Ceiling sliders, disabled/dimmed/non-interactive while SAFETY CLIP is off
> (`enabled` flag on `toggle_in`/`SliderConfig`). Presets write the 4 new keys; old 41-key
> v1 preset still loads with clip defaults; `src/presets.rs` split into
> `src/presets/{mod,format,manager}.rs` with unchanged crate exports. Golden hashes
> unchanged; new transfer/bounds/monotonicity/bit-equivalence tests, robustness matrices
> with soft on, rt_alloc soft-path coverage and `full_process_stereo_sample_soft_clip`
> bench (307.89 ns hard vs 301.98 ns soft, criterion). `cargo fmt`/clippy clean;
> `cargo test`: **82 passed / 0 failed / 3 ignored**; preview harness verified at 100 % and
> 150 % (disabled row 2 ignores clicks, enabling SAFETY CLIP brightens, SOFT CLIP toggles,
> sliders move). See [[ADR-0013 Soft Clip Limiter Stage]]. Bundle rebuilt
> `2026-12-21T03:57:59Z` (7,778,816 B; CLAP and VST3 byte-identical, SHA-256
> `8F958AB22B4863E6…`). Interactive FL Studio pass on this build remains **UNVERIFIED**
> (owner).
>
> **Remediation Phase 8 - 2026-12-21/22 (Proposal 01 + U-4 envelope shaping).** Added three
> additive global envelope controls (`env_time_scale` 0.25–4.0, default 1.0;
> `env_slow_scale` 0.5–4.0, default 1.0; `env_curve` 0.0–1.0, default 0.0) → **54 parameters
> (43 float + 11 bool)**. Defaults are bit-identical: all 880 pre-existing golden hashes are
> unchanged; 3 new golden configs (`env_time_scale_0p5`, `env_time_scale_2`, `env_curve_1`)
> add 120 cases (1000 total) in a separate commit. `env_times` keeps the legacy product
> order; `EnvelopeFollower` precomputes effective pole coefficients per block from the curve
> law, so `env_curve == 0` copies the raw exponential coefficients bit-for-bit and no
> per-sample branch or `powf` enters `process()`. A new **ENVELOPE SHAPING** accordion
> (closed by default, between the rack and Web Mode Controls) exposes row 1 global Time
> Scale / Slow Scale / Curve and row 2 the 12 per-band multipliers grouped Low/Mid/High
> (Fast Atk/Fast Rel/Slow Atk/Slow Rel), closing U-4. Sliders, toggles and accordion headers
> now take keyboard focus on pointer click as well as Tab (visible outline); sliders install
> an arrow-key focus lock filter (`Arrow`/`Shift+Arrow`/`Home`/`End`), toggles/headers
> activate with Space/Enter. Preview harness verified at 100 % (open/scroll, click-jump,
> focus ring, arrows/Home/End, Space toggle). Presets write the 3 keys and old 41-key v1
> presets restore defaults via P1 (`PRESET_VERSION` stays 1). `cargo fmt`/clippy clean;
> `cargo test`: **95 passed / 0 failed / 3 ignored**; golden 1000 cases green; 15-case bench
> adds `transient_shaper_process_sample_curve1` 10.71 ns vs 10.70 ns exponential. See
> [[ADR-0014 Global Envelope Shaping]]. Bundle rebuilt `2026-12-22T04:47:27Z`
> (7,794,688 B; CLAP and VST3 byte-identical, SHA-256 `76EC534B8C77BC26…`). Interactive FL
> Studio pass on this build remains **UNVERIFIED** (owner).
>
> **Remediation Phase 9 - 2026-12-22 (Proposal 05 stereo detection modes).** Added two
> additive host parameters (`stereo_mode` `IntParam` 0 Independent / 1 Linked / 2 Mid-Side,
> default 0; `stereo_link` `FloatParam` 0–100 %, default 0.0) → **56 parameters (44 float
> + 11 bool + 1 int)**. Defaults are bit-identical: all 1000 pre-Phase-9 golden hashes are
> unchanged; 2 new golden configs (`linked_100`, `mid_side`) add 80 cases (1080 total) in a
> separate commit. DSP: independent is the original untouched two-channel path; linked
> keeps L/R audio and blends each band's own envelopes with a preallocated `LinkedDetector`
> mid signal (`env = (1 - link) * own + link * mid`, explicit `link == 0` bit-identical
> branch; only detection is shared); mid/side encodes `M = 0.5*(L+R)` / `S = 0.5*(L-R)` into
> the two channel processors and decodes wet + raw reference before `finalize_sample`, so
> Mix/Delta/output gain/guard/Safety Clip/clamp run on decoded L/R (Web combs remain
> per-channel M/S-axis state). Mono path unchanged; invalid mode > 2 falls back to
> independent; `stereo_link` is inert outside Linked. GUI: reusable `segmented()` selector
> in `src/gui/widgets/toggles.rs`; Advanced body grows 64 → 90 px with row 3
> `STEREO DETECTION` + `Link` slider (dimmed/pointer-disabled unless Linked); rows 1-2 keep
> their positions. Presets: `ParamValue::Int(i32)` ordered before `Float`; `PRESET_VERSION`
> stays 1, the 41-key v1 fixture restores defaults, P1 recall emits 56 balanced gestures.
> Tests: new `tests/dsp_stereo_modes.rs` (4), `rt_alloc` stereo mode/link sweep (3 total),
> robustness matrices across modes, golden 1080 cases, bench 17 cases (`linked_100`
> 436.34 ns, `mid_side` 203.63 ns, independent 295.87 ns). `cargo fmt`/clippy clean;
> `cargo test`: **103 passed / 0 failed / 3 ignored**; clap-validator 33/0/0/11; preview
> smoke pass; bundle rebuilt `2026-12-22T08:00:33Z` (7,825,920 B; CLAP and VST3
> byte-identical, SHA-256 `9368536F9B7493D0…`). See [[ADR-0015 Stereo Detection Modes]];
> interactive FL Studio pass on this build remains **UNVERIFIED** (owner).
>
> **Remediation Phase 10 - 2026-12-22 (Proposal 04 oversampling + latency reporting).**
> Added one additive, non-automatable `IntParam`: `oversample` 0 Off / 1 2x / 2 4x
> (default 0) → **57 parameters (44 float + 11 bool + 2 int)**. Off is bit-identical
> (all 1080 pre-Phase-10 golden hashes unchanged; `oversample_2x`/`oversample_4x` add 80
> cases = 1160 in a separate commit). New `src/dsp/oversample.rs`: two cascaded
> linear-phase Kaiser half-band FIR stages (65 / 33 taps, exact zero even taps, unity DC,
> 2x interpolation gain) in fixed inline ring buffers; `SpectralProcessor` upsamples, runs
> the whole existing chain at `fs × factor` through the finalizer, then downsamples.
> Latency **32 samples at 2x / 40 at 4x** (0 off), reported via
> `ProcessContext::set_latency_samples` only when changed; internal-rate cap **768 kHz**
> (4x ≤ 192 kHz host, 2x ≤ 384 kHz, fallback to lower factor); comb capacity reserved in
> `new()`/`activate()` for the real rate × max factor (allocation-free `process`).
> Internal ceiling **1.8** while oversampling + host ±2.0 clamp after decimation
> (measured deviation, ADR-0016). Measurement gate (`docs/oversampling_measurement.md`):
> non-harmonic energy improvement safety-clip **+17.04 / +29.76 dB** (2x/4x), Web
> feedback 0.95 +12 dB **+15.59 / +25.95 dB**; gate passes. GUI: reused `segmented()`,
> Advanced body 90 → 124 px, row 4 `OVERSAMPLING` + `Latency: N samples`; rows 1-3
> unchanged. Presets: integer key, `PRESET_VERSION` stays 1, P1 emits 57 gestures.
> Third documented vendored nice-plug CLAP patch (latency callback only from activate;
> clap-validator green **33/0/0/11**). `cargo fmt`/clippy clean; `cargo test` **114 passed
> / 0 failed / 4 ignored**; 19-case bench (`full_process_stereo_sample` 301.47 ns,
> `oversample_2x` 674.27 ns = 2.24x, `oversample_4x` 1331.03 ns = 4.42x). Bundle rebuilt
> `2026-12-22T09:06:26Z` (7,830,016 B; CLAP/VST3/dll byte-identical, SHA-256
> `3227341ADDA8C5DC5C66A12C9CB4325AA5E0CDCF43849177BCE83898F95BB162`). See
> [[ADR-0016 Oversampling and Latency Reporting]]; interactive FL Studio pass on this
> build remains **UNVERIFIED** (owner). Phase 11 not started.

> **Hardening update - 2026-12-10 (branch `hardening`).** The editor-reopen panic was
> refuted: nice-plug 0.3 calls `Plugin::editor()` once at construction and reuses the
> stored editor, so `take().unwrap()` cannot be reached by a host close/reopen. The DC
> caption now says input-side blocker / output-side clip, the analyzer curves are derived
> from the real LR4 coefficients, the spectrum drain uses a fixed ring, and a Windows CI
> workflow (`.github/workflows/ci.yml`) runs build/test/bench-compile/clippy. A counting
> allocator test (`tests/rt_alloc.rs`) now enforces allocation-free DSP, and
> `tests/golden_dsp.rs` pins 800 deterministic renders. Test count is now **33 passing**
> (`cargo test`, 2026-12-12; 28 lib + 1 golden + 2 robustness + 1 RT-alloc). See
> `READOUT_VERIFICATION.md`, `PROGRESS.md` and `docs/bench_baseline.md` at the crate root.
>
> **Phase 3 / B1 - 2026-12-12.** Web-mode comb filters now use a fractional,
> linearly-interpolated delay and a 20 ms per-sample glide instead of integer jumps, and
> the buffer is 19 201 samples so 50 ms fits at 384 kHz. Web-on golden hashes were
> regenerated deliberately; all other hashes are unchanged. See
> [[ADR-0008 Interpolated Smoothed Comb Delay]].
>
> **Phase 3.5-8 hardening - 2026-12-14 (branch `gui-neon`).** CLAP host validation is
> green (33 success / 0 failed / 0 warnings / 11 skipped) after bounding `state.load`,
> requesting a parameter rescan after restore, stable parameter text, and enabling FTZ.
> Test count is now **35 passing** (2 ignored generators). Five Tier C proposals and
> `LESSONS_NICE_PLUG.md` were added under `docs/proposals/` and the crate root. See
> [[ADR-0009 Vendored nice-plug for CLAP state fixes]] and
> `docs/hardening/ADVERSARIAL_REVIEW.md`.
>
> **Feature update - 2026-12-15 (branch `gui-neon`).** Per-band solo/bypass landed
> (`docs/proposals/02-band-solo-bypass.md`): six additive bool parameters, a 15 ms
> per-sample routing crossfade in `ChannelProcessor`, and compact **S / B** chips in each
> band-card header. All-off keeps the original sum path, so every pre-existing golden hash
> is unchanged; two new golden configs (`solo_low`, `bypass_mid`) add 80 cases. Parameter
> count is **47 (37 float + 10 bool)** and `cargo test` is **41 passing** (2 ignored
> generators). See [[ADR-0010 Per-Band Solo and Bypass Routing]].

## ✅ Implemented and present in source

- **Plugin shell** (`src/lib.rs`): `SpectralOrgasm` implements `Plugin`, `ClapPlugin`,
  `Vst3Plugin`; stereo (2→2) and mono (1→1) I/O layouts; exports via
  `nice_export_clap!` / `nice_export_vst3!`.
- **DSP chain** (`src/dsp/`): input gain (10 ms linear ramp; exact min = 0) → D1 sanitize
  → optional DC blocker → LR4 3-band crossover (low band compensated by a high-split
  all-pass, D5) → per-band dual-envelope transient shaper + band gain → optional per-band
  comb filters ("Web mode", 10 ms toggle fade + one-time buffer clear, D2) → per-band
  solo/bypass router → stereo detection routing (independent default / linked shared mid
  detector / mid/side encode-decode, [[ADR-0015 Stereo Detection Modes]]) → wet/raw-reference
  mix (or Delta; reference = ordered raw band sum,
  D4) → output gain ramp → optional safety clip (hard clamp default, or memoryless
  soft-knee curve via `clip_soft`, [[ADR-0013 Soft Clip Limiter Stage]]) → final ±2.0
  clamp. See [[Audio Signal Flow]].
- **Hot-path optimization (2026-11-10, output-identical):** `TransientProcessor` caches
  the dB→linear gains instead of calling `powf` per sample; `CombFilter` advances its
  write pointer with increment + compare instead of a runtime-divisor integer modulo.
  Bench (corrected methodology) puts the full stereo sample at **463 ns ≈ 2 % of a core
  at 44.1 kHz**, with the removed conversion estimated at ≈ 28 % of that path
  ([[Benchmarks]]). Tests green and bundle rebuilt after the change.
- **60 host parameters** (`src/params.rs`, 47 `FloatParam` + 11 `BoolParam` + 2 `IntParam`):
  crossovers, per-band Attack/Sustain/Gain/Pump, envelope base times + 12 per-band multipliers
  + 3 global envelope controls (`env_time_scale`, `env_slow_scale`, `env_curve`), in/out
  gain, mix, Web mode, Delta, 3×3 comb controls, per-band Solo/Bypass, Safety Clip, DC
  Blocker, the clip curve (`clip_soft`, `clip_threshold`, `clip_knee`, `clip_ceiling`),
  stereo detection (`stereo_mode`, `stereo_link`) and oversampling (`oversample`). See
  [[Parameter Architecture]].
- **GUI** (`src/gui/`): custom `egui` editor with header + preset bar, three band cards
  (each with S / B audition chips), integrated spectrum/crossover analyzer with draggable
  handles, utility rack, collapsible **Envelope Shaping** (global Time/Slow/Curve + 12
  per-band multipliers), Web-mode and Advanced sections (Advanced row 2 holds Soft Clip +
  Threshold/Knee/Ceiling, disabled while Safety Clip is off; row 3 holds the STEREO
  DETECTION segmented selector + Link slider, disabled unless Linked; row 4 holds the
  OVERSAMPLING selector OFF/2X/4X + `Latency: N samples`). Clicking the title opens a
  **GUI-scale menu** (50-200 %, "Set N% as default"); the bottom-right **corner grip**
  scales continuously, as does resizing the window from the host. Sliders, toggles and accordion headers support keyboard focus
  (visible outline; Space/Enter / Arrow keys / Home/End). See [[UI Overview]] and
  [[ADR-0007 GUI Scale via Zoom Factor]] / [[ADR-0017 Window-Derived GUI Scale]].
- **Spectrum** (`src/spectrum.rs`): FFT-2048 Hann-windowed `realfft` analyzer fed by a
  lock-free `rtrb` ring buffer; runs on the GUI thread only. The rolling window is a
  fixed `[f32; 2048]` ring (no per-sample front removal or reallocation).
- **Presets** (`src/presets/`: `mod.rs`, `format.rs`, `factory.rs`, `library.rs`): JSON presets
  (save/load/delete/import, versioned `v1`, built-in "Clean" seeded into the platform data
  dir; old/partial presets reset omitted keys to defaults). Import runs the `rfd` native file
  dialog on a background thread and applies the result on the GUI thread (2026-12-20 fix
  for an FL Studio 26 host crash / UI deadlock when the modal dialog was opened inside the
  editor callback).
- **GUI preferences** (`src/gui/settings.rs`): `UiSettings` persists the GUI scale to
  `<platform data dir>/ui.json`, clamped to 50–200 %, best-effort I/O (a read-only data dir
  falls back to 100 %).
- **Standalone preview** (`src/bin/preview.rs`): `cargo run --release --bin preview`
  opens the real editor in its own window with a synthetic test signal.
- **Build pipeline**: `xtask` bundler (`cargo xtask bundle` / `bundle-macos`), Inno Setup
  `installer.iss`, GitHub Actions workflow for macOS CLAP. See [[Build Guide]].
- **Tests & benches**: inline `#[cfg(test)]` modules in `transientshaper`, `combfilter`,
  `biquad`, `chain`, `params`, `presets` (`format`/`manager`), `gui::widgets`,
  `gui::settings`, `gui::analyzer`, `spectrum`,
  plus integration tests `tests/dsp_recovery.rs`, `tests/dsp_web_transitions.rs`,
  `tests/dsp_crossover_sum.rs`, `tests/dsp_gain_ramp.rs`, `tests/dsp_block_invariance.rs`,
  `tests/dsp_automation.rs` (shared helpers `tests/common/mod.rs`), `tests/dsp_stereo_modes.rs`,
  `tests/dsp_oversampling.rs`, `tests/golden_dsp.rs`, `tests/rt_alloc.rs` (4 tests),
  `tests/robustness.rs` - **114 passing tests** (`cargo test`, 2026-12-22; 4 ignored
  generators/sweep/measurement gate). Criterion bench
  `benches/dsp_benchmarks.rs` includes the original 7 cases plus Phase 0 corrected-path
  cases (`mix50`, `mix0`, `delta`, `gain_muted`, `gain_ramp`, `block512_web_toggle`),
  Phase 7 `full_process_stereo_sample_soft_clip`, Phase 8's
  `transient_shaper_process_sample_curve1`, Phase 9's
  `full_process_stereo_sample_linked_100` / `full_process_stereo_sample_mid_side` and
  Phase 10's `full_process_stereo_sample_oversample_2x` /
  `full_process_stereo_sample_oversample_4x` (19 cases); baseline in `docs/bench_after.md`
  / `docs/bench_baseline.md`. See [[Testing Overview]].

## 📦 Build artifacts observed in repo (derived)

- `target/release/spectral_orgasm.dll` (+ `.pdb`, import libs) — release build exists
- `target/bundled/Spectral Orgasm.clap` and `target/bundled/…/Spectral Orgasm.vst3` — bundle exists
- `target/release/preview.exe` — preview harness has been built
- `installer_output/Spectral Orgasm Setup.exe` + `.zip` — installer has been produced
- `target/criterion/…` — criterion baselines/history from the 2026-11-10 runs ([[Benchmarks]])
- Legacy leftovers: `target/release/spectral_orgasm_{clap,vst3}.dll`,
  `target/release/standalone_ui.exe` — from older build systems, **not** produced by the
  current pipeline (xtask reports them as legacy/ignored)

> **2026-12-20 fix (code):** Preset IMPORT no longer opens the native file dialog on the
> egui/baseview UI thread. It now spawns a worker thread for `rfd` and polls the result via
> `mpsc::try_recv()` in the frame, preventing the FL Studio 26 UI deadlock/crash reported on
> import click. Re-bundled (`target/bundled/...` updated 2026-12-20). Manual FL Studio 26
> retest: **PASS** in FL Studio 26 for both VST3 and CLAP — IMPORT no longer
> crashes/freezes plugin or host. Not yet retested: cancel path, valid/malformed import
> behaviour.

## ❌ Not present / not verified

- **Automated test CI** - `.github/workflows/ci.yml` runs `cargo fmt --all -- --check`,
  `cargo build`, `cargo test`, `cargo bench --no-run` and
  `cargo clippy --all-targets -- -D warnings` on Windows for pushes to main/hardening/gui-neon
  and PRs. The macOS workflow remains manual.
- **RT-safety enforcement** - `tests/rt_alloc.rs` installs a thread-local counting
  allocator and asserts zero allocations across parameter/mode changes in the DSP chain
  (added 2026-12-10). It covers `SpectralProcessor`, not the host wrapper in
  `SpectralOrgasm::process()`.
- **No controlled multi-run in-DAW measurement** — the owner supplied a same-project A/B
  on 2026-11-11 (Spectral Orgasm 1.3 % / 150 µs vs kHs 0.7 % / 78 µs per block, ≈ 1.9×;
  buffer inferred as 512 @ 44.1 kHz), but it is one snapshot per plugin and no
  block-level `prepare_block` measurement exists — see [[Benchmarks]].
- **Owner-manual FL Studio gate passed (2026-12-19)** for tested build `3b7e950` / VST3
  bundle `11:02:32Z` (44.1 & 48 kHz, buffer 2048); no automated agent DAW/plugin-load test
  exists yet, and the current post-review bundle requires manual delta retest.
- **No product/marketing docs** beyond the Cargo description and the YouTube homepage link.
- **Git history exists in this checkout** - vault history notes citing old "no git binary"
  text are historical; current commit SHAs are in `git log` and handoff notes.

## ⚠️ Known discrepancies (docs vs. code)

The repo's older Markdown (`README.md`, `Spectral_Orgasm_MEMORY.md`, prompt files) describes
a **Slint-based** UI stack, `build.rs`, `assert_no_alloc`, `ringbuf`, `plotters` — none of
which exist in the current `Cargo.toml`/`src/`. The code is on **egui + nice-plug-egui**.
Full list: [[Documentation Discrepancy Log]].

## 🧭 Suggested next steps (proposal, not commitments)

1. ✅ **DONE 2026-11-10** — benchmark methodology fixed (`black_box` dB args) and
   comb/full-`process()` coverage added; re-baselined ([[Benchmarks]]).
2. Fix or annotate the stale `README.md` GUI/Slint sections (requires owner approval).
3. Add a CI workflow that runs `cargo test` on push.
4. Investigate suspects in [[Known Bugs and Technical Debt]].
5. Optional: block-level/amortized `prepare_block` measurement and a controlled in-DAW A/B
   (see [[Benchmarks]] gaps).
