---
title: Known Bugs and Technical Debt
role: development
verification: verified
verified_on: 2026-12-22
status: open
sources: [src/lib.rs, src/gui/mod.rs, src/gui/settings.rs, src/spectrum.rs, src/dsp/combfilter.rs, src/dsp/chain.rs, src/dsp/biquad.rs, src/dsp/crossover.rs, src/params.rs, src/presets/, benches/dsp_benchmarks.rs, tests/, MANUAL_TESTS.md, repo-root files]
---

# Known Bugs and Technical Debt

Observed issues, suspects and debt — **none of these were reproduced by running the
plugin during the documentation session**; entries say what evidence exists.
Reproduce → file with [[Bug Report]] → fix → update this note.

Severity: 🟥 high (likely user-visible/breaking) · 🟨 medium · 🟦 low/cleanup.
`confidence` = whether the issue is verified in code vs. only suspected.

## Resolved in hardening — 2026-12-10

Branch `hardening`; details and command evidence in the crate-root `READOUT_VERIFICATION.md`
and `PROGRESS.md`.

- **#1 editor reopen** — **refuted**, not a bug: nice-plug 0.3 calls `editor()` once at
  construction (`clap/wrapper.rs`, `vst3/inner.rs`) and reuses the stored editor. The
  `take().unwrap()` is a latent footgun, not a host-facing panic. No code change.
- **#3 DC caption** — fixed: caption now says "DC blocker at input • safety clip at output".
- **#4 analyzer curves** — fixed: plot evaluates the real `BiquadCoeffs` LR4 response; test
  checks -6.02 dB at cutoff, ~24 dB/octave slope and the three-band sum.
- **#5 RT enforcement** — fixed: `tests/rt_alloc.rs` counting allocator, zero allocations.
- **#6 test CI** — fixed: `.github/workflows/ci.yml` (Windows build/test/bench-compile/clippy).
- **#9 spectrum drain** — fixed: fixed-size ring buffer, no `Vec::remove(0)`.
- **#10 `.cargo/config.toml` comment** — fixed to describe the single-cdylib bundle flow.
- **NaN robustness** — fixed during Phase 1: non-finite final samples are replaced with
  silence before Safety Clip/clamp (`tests/robustness.rs`).
- **#7/#8 stale docs and junk** — README and `Spectral_Orgasm_MEMORY.md` refreshed;
  `src/gui/mod.rs.bak` and the empty `Spectral_Orgasm` file removed (verified stale).
  Historical prompts and the owner's `Previous Working build...` folder were left in place.

## Resolved in Phase 0 DSP correctness — 2026-12-18

Branch `gui-neon`; evidence in `PROGRESS.md` and
`docs/hardening/HANDOFF_PHASE0.md`; decisions in
[[ADR-0011 Phase 0 DSP Correctness Hardening]].

- **Invalid/overflow samples poisoned state (D1)** — fixed: input×gain sanitized before DC,
  non-finite filter state reset, finite guards in envelopes/transients/biquads/combs; T3
  recovery tests pass.
- **Web toggle clicks and stale history (D2)** - fixed: 10 ms Web fade and one-time
  `invalidate_history()` when off-fade settles (ADR-0012, 2026-12-19: O(1) valid-length
  invalidation replaced the 19,201-float clear); T5 tests pass.
- **Partial preset recall left stale host values (D3, P1)** — fixed: `Preset::apply`
  restores all defaults then overlays typed present keys via 47 balanced gestures; 41-key
  v1 fixture unchanged; T6 tests pass.
- **Three-band neutral sum not flat (D5)** — fixed: low-band all-pass at the high split;
  48 kHz worst 0.075 dB (96 kHz f32 low-split corner 0.370 dB logged); T1 pass.
- **Mix/Delta phase mismatch (D4)** — fixed: reference is the ordered post-D5 raw band
  sum; Mix 50% == wet within 0.001 dB, neutral Delta cancels; T2 pass.
- **Gain minimum audible and abrupt changes (D6, GAIN M)** — fixed: exact `-24 dB` maps to
  true 0.0 with `-inf` readout/parser and shared 10 ms linear ramps; T9 pass. Input-mute
  still leaves ~67 ms of crossover ring-down before exact zeros; output mute is exact
  immediately.
- **Golden reference** — regenerated in a dedicated commit: 704 non-silence hashes
  changed, 176 silence hashes identical (880 cases).
- **Reautomation zipper candidate** — measured in T7: neutral Mix steps stay <=0.004 and
  gain ramps are smooth; abrupt low-split changes ring through the compensated 4 kHz
  all-pass between blocks (post-warm-up adjacent jump 0.0102 on the test cosine). No
  general parameter smoothing was added; audibility still unmeasured in a DAW.

## Resolved from docs/overview review - 2026-12-19

- **Comb Web-off clears moved off the audio callback spike** — `CombFilter` now tracks
  `valid_len`; `invalidate_history()` is O(1) and reads beyond valid history return silence,
  bit-identical to a fresh zeroed comb at 44.1/48/96/384 kHz; golden hashes unchanged.
  See [[ADR-0012 O(1) Comb History Invalidation]].
- **Gain badges at range minimum** — Input/Output slider readouts share the `-inf` mute rule
  with the host formatter (`format_gain_db`), so the editor reports `-inf` at bottom.
- **Slider click-to-jump** — a plain click on a slider track now jumps to the pointer
  position; drag and double-click reset covered by egui interaction tests.
- **Formatting/lint gate** - `cargo fmt --all -- --check` enforced in CI; source formatted in
  a dedicated commit.

## Resolved in remediation Phase 6 - 2026-12-21

- **Pressed / pointer-down paint state (ui-review U-3)** - every painted control type
  (knob, value pill, slider, mini toggle, `toggle_in`, accordion header) now paints a
  distinct held state one step darker/more saturated than hover. Changes are instant (no
  easing) and keep geometry and hit areas unchanged (`theme.rs` + `src/gui/widgets/`).
- **Runtime visual verification (ui-review U-6)** - checks recorded in `MANUAL_TESTS.md`
  (preview harness, not a DAW): gain In/Out `-inf` badge, slider click/drag/double-click,
  200 % zoom with ScrollArea reaching the footer, long preset names, and hover/pressed/
  disabled visuals at 100 % and 150 %. Two defects were found and fixed:
  - long preset names overflowed the dropdown/list into neighbouring controls; names are
    now ellipsized with `theme::paint_text_truncated`;
  - the floating scroll bar covered the footer version and the IMPORT edge at 200 %;
    the scroll bar is now solid and reserves its gutter whenever it is shown.
- **Phase 8 update (2026-12-21):** the 12 per-band envelope multipliers are no longer
  host-only: the ENVELOPE SHAPING accordion exposes them with the 3 global envelope
  controls ([[ADR-0014 Global Envelope Shaping]]). Older Phase 6 notes that said they stay
  host-only are superseded.

## Resolved in remediation Phase 10 - 2026-12-22

- **Oversampling + latency reporting shipped** ([[ADR-0016 Oversampling and Latency Reporting]]):
  `oversample` `IntParam` (Off/2x/4x, non-automatable), 57 params total; two cascaded
  Kaiser half-band FIR stages in fixed inline rings around the whole chain; off path
  bit-identical; latency 32/40 host samples reported on change; 768 kHz cap; comb buffers
  reserved in `new()`/`activate()`. Measurement gate passed
  (`docs/oversampling_measurement.md`).
- **Output ceiling conflict resolved:** internal ceiling 1.8 while oversampling + host ±2.0
  clamp after decimation; without the internal margin a host-rate clamp re-introduced
  aliasing and the Web gate failed (5.65/6.65 dB); without the post clamp hostile inputs
  reached 2.68 > ±2.0.
- **CLAP latency callback outside `activate`**: third documented nice-plug vendor patch
  (`vendor/nice-plug-0.3.0/PATCHES.md` §3) fixed 3 clap-validator parameter-test failures;
  validator green 33/0/0/11.
- **Stale docs corrected:** proposal 04 `CombFilter::reset()` full-fill claim (now O(1)
  `invalidate_history`), filter count/capacity, probe frequency caveat (6.3 kHz = 44.1/7)
  recorded in [[Documentation Discrepancy Log]].

## Open items

### ✅ 1. Editor reopen "likely panics" — **REFUTED** (latent footgun only)
- **Status 2026-12-10: REFUTED (no code change).** The `take().unwrap()` is real
  (`src/lib.rs:109-117`) and stays a latent footgun, but no host path reaches a second
  call: `Plugin::editor()` is queried once at instance construction, and each open calls
  `Editor::spawn()` (see `README`-adjacent evidence in `READOUT_VERIFICATION.md` §A1,
  `nice-plug-core-0.3.0/src/plugin.rs:170-180`, `editor.rs:208-244`). Reopen uses the
  stored editor handle. Kept here only as a maintenance warning.

### ✅ 2. Comb delay changes jump without interpolation — **fixed 2026-12-12**
- **Was:** `set_delay_ms` recomputed an integer `delay_samples`; `process()` read at the
  new offset immediately → discontinuity while a slider moved; 10 000-sample buffer could
  not hold 50 ms above ~200 kHz.
- **Now:** fractional `f32` delay with linear interpolation, `delay_current` glides to the
  target with a 20 ms one-pole per sample, buffer is 19 201 samples (50 ms @ 384 kHz).
  See [[ADR-0008 Interpolated Smoothed Comb Delay]] and [[Web Mode Comb Filter]].
- **Verified:** unit tests (interpolation split, glide convergence, 384 kHz max delay,
  rate change); golden web hashes regenerated deliberately. DAW click test still listed in
  `MANUAL_TESTS.md` (no DAW in this environment), so audibility remains **unmeasured**.

### ✅ 3. GUI caption wrong: "DC Blocker … applied at the output" — **fixed**
- Caption now reads "DC blocker at input • safety clip at output"
  (`src/gui/mod.rs`, Tier A A2). See [[DC Blocker and Safety Clip]].

### ✅ 4. Analyzer display curve is LR2-shaped, labelled LR4 — **fixed**
- The analyzer now evaluates the real LR4 `BiquadCoeffs` response instead of the
  hand-written `1/(1+r²)` curve, with a test for the −6.02 dB point, ~24 dB/oct slope and
  the three-band sum (`src/gui/analyzer.rs`, Tier A A3). See [[Three-Band Crossover]].

### 🟦 5. RT-safety enforcement is test-only
- **Confidence:** verified. `assert_no_alloc` is not a dependency. `tests/rt_alloc.rs`
  (thread-local counting allocator, 5 tests) proves the DSP chain is allocation-free after
  warm-up and, since 2026-12-24, that `SpectralOrgasm::process()` is allocation-free from
  the first call after `activate` (stand-in host, not the CLAP/VST3 wrappers). It is not run
  in release. See [[Threading and Real-Time Safety]] (proposal section).

### ✅ 6. No CI for tests — **fixed**
- `.github/workflows/ci.yml` (Windows) runs `cargo build`, `cargo test`,
  `cargo bench --no-run` and `cargo clippy --all-targets -- -D warnings` (Tier A A5).

### 🟦 7. Stale root documentation (see the full log)
- **Confidence:** verified. `README.md` (Slint/plotters, old window size, wrong installer
  input dir), `Spectral_Orgasm_MEMORY.md` (Slint-era stack), finished task
  `PROMPT_FOR_NEXT_AGENT.md`, `gui_redesign2.md`/`spectral-orgasm-redesign-prompt.md`
  (historical). Misleads humans and agents → [[Documentation Discrepancy Log]].

### 🟦 8. Repo hygiene leftovers
- `src/gui/mod.rs.bak` (559-line backup of an older editor),
  empty 0-byte file `Spectral_Orgasm` at root, `Previous Working build of the vst plugin/`
  folder, `Cargo.lock.old`/`*.log` gitignored patterns, legacy binaries in
  `target/release/` (`standalone_ui.exe`, `spectral_orgasm_{clap,vst3}.dll`).
  Harmless but confusing; deletion needs owner approval (this task does not delete).

### ✅ 9. `spectrum.rs` front-removal drain — **fixed**
- Now a fixed `[f32; 2048]` ring with `write_pos`/`filled`; no `Vec::remove(0)`, no
  reallocation. Ring-order and not-yet-full tests added (Tier A A4).

### ✅ 10. `.cargo/config.toml` comment is legacy — **fixed**
- Comment now describes the single `spectral_orgasm.dll` → xtask bundling flow.

### 🟦 11. Benches still miss some DSP glue
- 2026-11-10: added `comb_filter_process_sample` and full
  `SpectralProcessor::process_stereo_sample` (web off/on) benches — [[Benchmarks]].
- Still uncovered: `prepare_block` / param-snapshot cost (per block), DC blocker in
  isolation, and any block-level wall-clock CPU% measurement.
- **Phase 9 caveat (2026-12-22):** `full_process_stereo_sample_mid_side` passes the same
  `0.5` value for L and R, so `S == 0` and the right axis takes the shaper's silence fast
  path. Its 203.63 ns result measures the mid-dominant path, not a decorrelated stereo
  signal; a stereo-material (L != R) variant is not in the bench yet. Linked mode is
  measured at 436.34 ns vs 295.87 ns independent in the same run (+47.5 %; one extra
  3-band split + 6 follower updates per sample).

### ✅ 12. Preset IMPORT dialog deadlocked/crashed FL Studio 26 — **fixed 2026-12-20**
- **Confidence:** verified against code/deps (not reproduced in a DAW by this agent).
  Report: clicking IMPORT in FL Studio 26 (latest) crashed the plugin UI / host.
- **Cause:** `preset_bar` called `rfd::FileDialog::pick_file()` synchronously inside the
  egui `ui()` callback (`src/gui/mod.rs`). `nice-plug-egui` holds a non-reentrant
  `parking_lot::Mutex<A>` for the whole frame; the Windows `rfd` backend runs
  `IFileOpenDialog::Show()` on the calling thread, which pumps a modal message loop and
  re-enters baseview's `WM_TIMER` → `on_frame` → `ui()`, self-deadlocking on that mutex.
  (Secondary: `CoInitializeEx(APARTMENTTHREADED)` would fail on an MTA host UI thread.)
- **Fix:** capture `frame.baseview_window().platform_handle()` in `build()`, run the dialog
  on a spawned worker thread (parented to the plugin window), and collect the result with a
  non-blocking `mpsc::try_recv()` poll in `preset_bar`; the button shows `...` while
  pending. No dependency/version change. `cargo fmt/clippy/test` pass; bundled 2026-12-20.
- **Manual verification (owner, 2026-12-20):** PASS in FL Studio 26 for **both VST3 and
  CLAP** on the latest bundle (`6b86cb7`, `1B1ED22F…`) — plugin works with no issues and
  clicking IMPORT no longer crashes or freezes the plugin UI or the host (see
  `MANUAL_TESTS.md`).

### 13. Benchmark skipped the per-sample dB→linear conversion — ✅ FIXED 2026-11-10
- **Original issue (verified):** the shaper/chain benches passed **literal** dB values
  (`6.0`, `-3.0`, …), so `db_to_gain`'s `powf` could be constant-folded and the real
  conversion cost was never measured; the first before/after comparison was inconclusive.
- **Fix applied:** every dB argument now goes through `black_box`, and a
  `transient_shaper_process_sample_param_change` case forces a cache miss. The conversion
  now measures ≈ 22 ns per shaper call (31.84 vs 9.81 ns) — [[Benchmarks]].
- **Lesson:** don't pass literals to benches of conversion-heavy code; `black_box` the
  inputs you actually want measured.

### 🟦 14. VST3 host may ignore `resizeView` after a GUI-scale change
- **Confidence:** verified in dependency source, **not reproduced in a host yet**.
  Changing the GUI scale calls `egui::Context::set_zoom_factor`, and `egui-baseview` asks
  the host to resize the view. In VST3, a refusal is only logged
  (`nice_warn!` at `nice-plug-0.3.0/src/wrapper/vst3/view.rs:275-281`) and the child HWND
  keeps the new size, so the page could end up clipped; the zoom factor is not rolled back.
  CLAP (`host_gui.request_resize`, `.../clap/wrapper.rs:2915`) reverts on failure.
- **Mitigation today:** pick a scale the host accepts; the menu is re-openable, so a bad
  state is recoverable. A real fix would compare the achieved logical size against the
  requested one and revert the zoom. See [[ADR-0007 GUI Scale via Zoom Factor]].

### ✅ 15. Closed page overflowed the default window - **fixed 2026-12-25**
- Fix: the analyzer panel went from 330 to 296 px (the page was 34 px too tall) and the version
  text is inset from the resize grip. Checked in preview screenshots. Original report:
- **Confidence:** verified in the preview harness, 2026-12-22, both before and after the
  ADR-0017 resize change. At 1180×820 with all accordions closed a vertical scroll bar shows
  and the footer (hint line and version) is below the fold.

### 🟦 16. `editor_closed()` is never called
- **Confidence:** verified in dependency source (`nice-plug-egui` 0.4.0 declares the method
  and has no call site). `GuiContext` is not dropped and `presets.on_editor_closed()` never
  runs, so a pending preset import and the old window handle outlive the window. `build()`
  overwrites both context and handle on reopen.

*Items 17-22 come from the 2026-12-24 architecture survey. They were found by reading code
and none was reproduced. Left unfixed on purpose.*

### 🟨 17. Knob, value-pill and slider drags send a full gesture every frame
- `set_normalized` (`src/gui/widgets/mod.rs`) does begin/set/end on each call, so one drag
  is many host gestures and may flood undo or automation recording. The crossover drag in
  `src/gui/analyzer.rs` does one begin and one end.

### 🟨 18. Declared parameter smoothers are never stepped
- Nothing in `src/` reads `.smoothed`; values change per block. Only input/output gain,
  Web and solo/bypass have their own ramps. The "Smoothed" comment on `ProcessingValues` is
  misleading. Audible effect unverified.

### 🟦 19. A failed preset load still shows the preset as selected
- `src/gui/preset_bar.rs` sets the selection whether or not the load succeeded, so DELETE
  then targets that file.

### 🟦 20. Solo and bypass fade in from "all audible" after a reset
- `ChannelProcessor::reset` sets the gates to 1.0, so a muted band can be heard for up to
  15 ms. Web mode snaps to its target instead.

### 🟦 21. With oversampling on, a NaN/Inf input reaches the upsampling filter
- `process_stereo_sample` / `process_mono_sample` upsample before the input is sanitised, so
  one bad sample affects the filter's whole span rather than one sample.

### 🟦 22. Crossover curves are drawn at the host rate when oversampling is on
- The DSP designs its filters at the internal rate, so the curves can differ near Nyquist.

### ✅ 23. Presets past the bottom of the window could not be reached - **fixed 2026-12-25**
- The preset list now scrolls; regression tests in `src/gui/preset_bar.rs`.

### ✅ 24. Preset list rows lost clicks to the controls beneath - **fixed 2026-12-25**
- Rows were painted on a foreground layer but hit-tested on the page layer, so controls drawn
  later won (owner report). The list is now a foreground `egui::Area`; regression test in
  `src/gui/preset_bar.rs`. Owner confirmed in VST3 and CLAP, 2026-12-25.

### ✅ 25. Enter in the preset name field did not save - **fixed 2026-12-25**
- The check now uses `lost_focus()`; test `enter_in_the_name_field_saves`.

## Candidate/unverified hypotheses (need reproduction before filing)

- Reautomation zipper on crossover sweeps (coefficients update instantly per block, no
  morph) — T7 measured bounded neutral Mix/gain steps and low-split ring-down, but audible
  zipper is still unverified in a DAW. See [[Three-Band Crossover]].
- Inter-sample overs after the ±2.0 hard clamp at low buffer rates — unmeasured. The
  opt-in soft-knee clip is also sample-peak only (no true-peak oversampling) and its
  harmonic/aliasing trade-off has not been auditioned in a host on the Phase 7 build
  (interactive owner pass UNVERIFIED).
- Mono instances leave the right `ChannelProcessor` allocated-but-idle — wasteful only;
  no functional issue found.
- **Stereo mode changes are block-quantised** (no smoothers, no crossfade between modes or
  link values; `prepare_block` picks up the new value). A mode switch while audio plays may
  click or jump in level; not auditioned in a DAW yet (Phase 9 build FL pass UNVERIFIED,
  see `MANUAL_TESTS.md` §6d).
- **Linked mode CPU cost** is one extra 3-band crossover split + 6 envelope updates per
  stereo sample (measured +47.5 % on `full_process_stereo_sample`, 436.34 ns vs 295.87 ns
  in the 2026-12-22 run). Correct by design, but worth remembering at high sample rates.
- **Oversampling pre-ringing and host-switching behaviour — UNVERIFIED:** the half-band
  FIRs are linear-phase, so transient pre-ringing is possible; factor changes are
  block-quantised, reset DSP history and rely on the host latency-restart handshake.
  Listening/PDC checks in FL Studio (CLAP + VST3, 2x/4x, switch while playing) are owner
  items in `MANUAL_TESTS.md` §Phase 10. 4x above 192 kHz host and 2x above 384 kHz
  silently fall back to the next lower factor by design (documented in ADR-0016).
- **Oversampling resampler overhead** is ~71 ns (2x) / ~125 ns (4x) stereo per host sample
  (total 2.24x / 4.42x baseline vs 2.1x / 4.1x proposal estimate). Scalar polyphase loops
  could be optimised if CPU becomes a concern; default Off pays nothing.
- **Phase 10 manual GUI/layout checks — UNVERIFIED:** Advanced row 4 (`OVERSAMPLING` +
  latency readout) at 100 %/150 %, factor switch while playing, host text/PDC round-trip;
  preview launch smoke passed only. See `MANUAL_TESTS.md` §Phase 10.

## Related

[[Project Status]] · [[Documentation Discrepancy Log]] · [[Current Priorities]] ·
[[Bug Report]] (template)
