---
title: "Session Handoff 2026-12-22 20-19 — Remediation Phase 10 oversampling + latency reporting"
type: session-handoff
project: spectral_orgasm (nice-plug VST3/CLAP)
working_directory: "C:\Users\AnonGamer1\Documents\vst_plugin_making_session\nice-plug_(project)\spectral_orgasm"
date: 2026-12-22
time: 20-19
status: complete
verification: verified
---

# Session Handoff — Remediation Phase 10 (oversampling + latency reporting)

## 1. Project & session context

- **Working directory:** `C:\Users\AnonGamer1\Documents\vst_plugin_making_session\nice-plug_(project)\spectral_orgasm`
- **Session objective:** execute remediation Phase 10 (proposal 04 oversampling/latency) on
  `gui-neon` from `9638df0`, including the mandatory measurement-first gate, tests, golden,
  GUI, docs/ADR, gates, bundle and commits; stop before Phase 11/owner manual checks.
- **Relevant systems:** `src/dsp/oversample.rs` (new), `src/dsp/chain.rs`,
  `src/dsp/combfilter.rs`, `src/dsp/band.rs`, `src/params.rs`, `src/lib.rs`,
  `src/presets/format.rs`, `src/gui/mod.rs`, `tests/dsp_oversampling.rs` (new),
  `tests/rt_alloc.rs`, `tests/robustness.rs`, `tests/golden_dsp.rs`,
  `benches/dsp_benchmarks.rs`, `docs/oversampling_measurement.md` (new),
  `vendor/nice-plug-0.3.0` (third documented CLAP patch), ADR-0016.

## 2. Completed work

- **Parameter:** `oversample: IntParam` (0 Off / 1 2x / 2 4x, default Off,
  `.non_automatable()`) → **57 params (44 float + 11 bool + 2 int)**. Snapshot
  `ProcessingValues.oversample: u8`; JSON integer key; `PRESET_VERSION` stays 1; old v1
  fixture restores Off; P1 recall emits 57 balanced gestures.
- **DSP:** `src/dsp/oversample.rs` — two cascaded linear-phase Kaiser half-band FIR stages
  (65 taps / 33 taps, exact zero even taps, center 0.5, unity DC, 2x interpolation gain)
  in fixed inline polyphase ring buffers. `SpectralProcessor::process_stereo_sample` /
  `process_mono_sample` upsample, run the whole existing internal chain at `fs × factor`
  through the finalizer (`process_stereo_internal` / `process_mono_internal`), then
  downsample. Off calls the original path directly (bit-identical, zero latency).
  Mono uses resampler channel 0; modes 0/1/2 work internally. Latency **32/40** host
  samples at 2x/4x; internal rate cap **768 kHz** (4x ≤ 192 kHz host, 2x ≤ 384 kHz, else
  fallback to lower factor). `prepare_block` reconfigures rate-dependent blocks on factor
  change allocation-free; comb capacity reserved for
  `ceil(0.05 × max_internal_rate) + 1` in `new()`/`activate()` (fallible
  `ensure_capacity_for_rate`, `update_sample_rate` returns bool); no allocation in
  `process`.
- **Ceiling deviation:** internal finalizer `finalize_sample_at` uses **1.8** only while
  oversampling, host `finalize_oversampled` still enforces finite **±2.0** after
  decimation; off path exact ±2.0. Rationale/measurements in ADR-0016 +
  `docs/oversampling_measurement.md`.
- **Latency reporting:** `SpectralOrgasm` calls `ProcessContext::set_latency_samples`
  only when `processor.latency_samples()` changes; `reported_latency` field. Verified API
  against vendor + registry `nice-plug-core-0.3.0`. **Third documented vendored patch**
  (`vendor/nice-plug-0.3.0/PATCHES.md` §3): CLAP `Task::LatencyChanged` records
  `latency_changed` when deactivated instead of calling `host_latency.changed` outside
  `activate`; fixed three clap-validator parameter-test failures. No dependency bump.
- **GUI:** Advanced body 90 → 124 px, row 4 `OVERSAMPLING` segmented selector
  (`OFF`/`2X`/`4X`) + `Latency: N samples` resolved from shared sample rate; rows 1–3
  unchanged; interactive layout not visually inspected (owner check).
- **Measurement gate** (`docs/oversampling_measurement.md`): proposal literal 6.3 kHz =
  44.1/7 (aliases fold onto harmonics; non-harmonic energy at FFT floor) and peak −1 dBFS
  never reaches the hard clip, so probe uses 6.173 kHz at −1 dBFS RMS. Results:
  safety-clip non-harmonic energy **+17.04 dB (2x) / +29.76 dB (4x)**; Web feedback 0.95
  +12 dB **+15.59 dB / +25.95 dB**; worst-inharmonic-spur improvements 19.73/30.47 and
  17.59/27.15 dB. Gate (10/15 dB) passes. Intermediate host-clamp failure recorded.
- **Tests:** new `tests/dsp_oversampling.rs` (4 active + 1 ignored gate); new
  `dsp::oversample` 5 unit tests; `rt_alloc` fourth zero-allocation factor-switch test;
  robustness matrices loop oversample 0/1/2; preset oversample round-trip/absence; params
  count/format tests; golden 1160 cases (80 added / 0 removed; all 1080 pre-Phase-10
  hashes byte-identical; new configs `oversample_2x`, `oversample_4x` in separate commit).
- **Bench:** 19 criterion cases; final numbers `full_process_stereo_sample` **301.47 ns**,
  `oversample_2x` **674.27 ns (2.24x)**, `oversample_4x` **1331.03 ns (4.42x)**; +71/125 ns
  resampler overhead, 6–8 % above proposal ratio estimates (reported).
- **Gates (all run on final tree):** `cargo fmt --all -- --check` clean; `cargo clippy
  --all-targets -- -D warnings` clean; `cargo test` **114 passed / 0 failed / 4 ignored**;
  `cargo bench --no-run` pass; `cargo bench --bench dsp_benchmarks` 19 cases; bundle
  `2026-12-22T09:06:26Z` (7,830,016 B, SHA-256
  `3227341ADDA8C5DC5C66A12C9CB4325AA5E0CDCF43849177BCE83898F95BB162`, CLAP/VST3/dll
  byte-identical); clap-validator **33 success / 0 failed / 0 warnings / 11 skipped**;
  preview smoke stayed alive >6 s.
- **Docs:** proposal 04 + README, remediation plan Phase 10/done rows, `PROGRESS.md`,
  `Logs.MD`, `docs/bench_after.md`, `docs/oversampling_measurement.md`, ADR-0016 + Index,
  Project Status, Home, Feature Inventory, Parameter Architecture, Audio Signal Flow,
  Threading/RT, Codebase Architecture, GUI Architecture, UI Overview, Theme/Widgets,
  Preset System, Testing Overview, Benchmarks, Current Priorities, Known Bugs,
  Discrepancy Log, DC Blocker/Safety Clip, Web Mode Comb Filter, DSP Research Index,
  `MANUAL_TESTS.md` §Phase 10 (owner checks marked UNVERIFIED), this handoff.
- **Commits:** two commits on `gui-neon` (feature + docs; golden configs/hashes separate,
  see `git log -3`), not pushed. Owner untracked files untouched; `FINAL_REPORT.md` owner
  deletion left unstaged; no `relics/`/installer changes.

## 3. Current working state

- **Implementing now:** nothing — Phase 10 complete pending commit/owner manual pass.
- **Investigated but unfinished:** interactive GUI/layout check of Advanced row 4 (100/150 %)
  and FL Studio listening/PDC checks; not possible in this environment.
- **Exact stopping point:** Phase 10 committed on `gui-neon`; **Phase 11 final release
  gate not started.**

## 4. Technical discoveries

- `ProcessContext::set_latency_samples(&self, u32)` / `ActivateContext::set_latency_samples`
  take `&self`, return `()`; wrappers dedupe with atomic swap. Calling from `process` only
  on change is correct. CLAP requires `host_latency.changed` inside `activate`; the
  vendored 0.3 wrapper called it outside when deactivated — see PATCHES.md §3.
- `IntParam::non_automatable()` exists as an inherent builder (registry integer.rs:372) and
  is required for a latency-changing factor; `.hide()` does not imply it.
- Linear-phase half-band decimation overshoots ~9 % on hard-limited signals (measured web
  peak 2.18 from internal ±2.0); a host-rate hard clamp then re-introduces aliasing. The
  internal 1.8 ceiling + post-decimation ±2.0 clamp resolves both gate and robustness.
- 6.3 kHz at 44.1 kHz is exactly fs/7 so harmonic aliases coincide with real harmonics;
  6.173 kHz probe separates non-harmonic aliasing. Peak −1 dBFS (0.891) never reaches a ±1
  hard clip; −1 dBFS RMS (peak 1.2606) does.
- `CombFilter` buffer sizing now depends on host rate × max supported factor; 44.1 kHz/4x
  → 8,821 slots/combs, 192 kHz/4x → 38,401.

## 5. Decisions

- [[ADR-0016 Oversampling and Latency Reporting]]: `IntParam` non-automatable, two-stage
  65/33-tap Kaiser half-bands, 32/40-sample latency, 768 kHz internal cap, internal 1.8
  ceiling + host ±2.0 clamp, third documented vendor CLAP patch, preset v1 unchanged.
- Measurement probe correction and filter/CPU evidence recorded in
  `docs/oversampling_measurement.md`.
- Golden configs/hashes split into a separate commit from code/docs, same as Phase 9.

## 6. Outstanding work

- **Owner, UNVERIFIED:** interactive FL Studio 26 pass on the Phase 10 bundle (VST3 + CLAP):
  Advanced row 4 at 100/150 %, selector/latency/PDC alignment, factor switch while playing
  and host restart, mono + stereo 2x/4x, pre-ringing listening check, Web loud signal/soft
  clip audition, preset save/reload with `"oversample"`, high host-rate fallback, host text
  / non-automatable automation check — checklist in `MANUAL_TESTS.md` §"Oversampling +
  latency checks - Phase 10".
- **Owner:** installed copies in `C:\Program Files\Common Files\{CLAP,VST3}` are old
  (`6b86cb7`); installer rebuild pending. Upstream the three vendor patches
  (`vendor/nice-plug-0.3.0/PATCHES.md`), then drop `vendor/` + `[patch.crates-io]`.
- **Next engineering phase:** Phase 11 final release gate (`docs/overview/REMEDIATION_PLAN.md`
  §Phase 11) — not started; all five proposals are implemented.
- Standing: paste original hardening megaprompt into `docs/hardening/MEGAPROMPT.md`
  (pending); root stale docs (`README.md`, `Spectral_Orgasm_MEMORY.md`) remain historical.

## 7. Immediate next steps (numbered, actionable)

1. Owner: run the `MANUAL_TESTS.md` §Phase 10 checks on the bundled Phase 10 build and
   record PASS/UNVERIFIED rows; refresh installed copies and rebuild installer.
2. When the owner asks to continue: run Phase 11 final release gates and reconciliation.
3. Do not push; keep owner untracked files out of commits; `relics/` remains read-only.

## 8. Important files

| Path | Why it matters |
|---|---|
| `src/dsp/oversample.rs` | half-band resampler + factor/latency/cap logic |
| `src/dsp/chain.rs` | internal-rate orchestration, ceiling 1.8/2.0, `finalize_sample_at` |
| `src/dsp/combfilter.rs`, `src/dsp/band.rs` | dynamic comb capacity |
| `src/lib.rs`, `src/params.rs`, `src/presets/format.rs`, `src/gui/mod.rs` | latency report, param, JSON, row 4 |
| `vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs` + `PATCHES.md` | third CLAP patch |
| `tests/dsp_oversampling.rs`, `tests/rt_alloc.rs`, `tests/robustness.rs`, `tests/golden_dsp.rs` | tests/golden |
| `docs/oversampling_measurement.md`, `docs/proposals/04-oversampling.md` §9, ADR-0016 | gate evidence + decisions |
| `docs/bench_after.md`, `knowledge/06 - Testing and Quality/Benchmarks.md` | 19-case bench record |
| `docs/overview/REMEDIATION_PLAN.md` | Phase 10 done; Phase 11 next |
| `MANUAL_TESTS.md` | Phase 10 owner checklist (UNVERIFIED) |
