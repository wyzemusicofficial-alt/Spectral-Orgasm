---
title: Known Bugs and Technical Debt
role: development
verification: verified
verified_on: 2026-11-12
status: open
sources: [src/lib.rs, src/gui/mod.rs, src/gui/settings.rs, src/spectrum.rs, src/dsp/combfilter.rs, src/dsp/chain.rs, benches/dsp_benchmarks.rs, repo-root files]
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

## Open items

### 🟥 1. Editor reopen likely panics — `initial_editor.take().unwrap()`
- **Confidence:** code-verified mechanism, *behaviour untested*.
- `SpectralOrgasm::editor()` does `self.initial_editor.take().unwrap()`. The `Option` is
  only populated once in `Default`. If a host closes and reopens the editor (second
  `editor()` call), `take()` returns `None` → `unwrap()` panics.
- **Check first:** whether `nice-plug` guards/re-creates the editor state before calling
  this — verify in the crate before "fixing". Fix direction: rebuild the editor on
  subsequent calls instead of unwrapping.
- `src/lib.rs` (editor fn).

### 🟨 2. Comb delay changes jump without interpolation
- **Confidence:** code-verified (no interpolation exists), audibility **unmeasured**.
- `set_delay_ms` recomputes integer `delay_samples`; `process()` reads at the new offset
  immediately → discontinuity while a slider moves. Candidate for smoothed delay
  (fractional delay or crossfade). See [[Web Mode Comb Filter]].

### 🟨 3. GUI caption wrong: "DC Blocker … applied at the output"
- **Confidence:** verified mismatch caption-vs-code.
- The DC blocker runs on the **input** side (before the crossover); only Safety Clip is
  output-side. `advanced_body()` in `src/gui/mod.rs` says protection stages are "applied
  at the output". Either move the caption or (bigger change) relocate the blocker —
  DSP relocation is a behaviour change requiring owner sign-off.
  See [[DC Blocker and Safety Clip]].

### 🟨 4. Analyzer display curve is LR2-shaped, labelled LR4
- **Confidence:** verified in code (`lr4_db` uses `1/(1+r²)`).
- Visual-only: the plotted crossover slopes (12 dB/oct) don't match the real 24 dB/oct
  cascade; −6 dB point matches. Fix: plot `1/(1+r⁴)`-family responses. Audio unaffected.
  See [[Three-Band Crossover]].

### 🟨 5. No RT-safety enforcement
- **Confidence:** verified absence. Older docs claim `assert_no_alloc`; not in
  `Cargo.toml`. Nothing stops a future alloc/lock sneaking into `process()`.
  See [[Threading and Real-Time Safety]] (proposal section).

### 🟨 6. No CI for tests
- **Confidence:** verified — only `.github/workflows/build-macos.yml` (manual macOS CLAP
  build). Nothing runs `cargo test` on any event.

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

### 🟦 9. `spectrum.rs` front-removal drain — O(n) per sample
- **Confidence:** verified (GUI thread only; audio unaffected). `sample_buffer.remove(0)`
  per pushed sample + one-time Vec growth. Cheap fix: `VecDeque` or ring-index buffer.

### 🟦 10. `.cargo/config.toml` comment is legacy
- Comment still describes `spectral_orgasm_{clap,vst3}.dll` outputs; xtask now bundles
  from `spectral_orgasm.dll` only. Update comment when convenient (config itself works).

### 🟦 11. Benches still miss some DSP glue
- 2026-11-10: added `comb_filter_process_sample` and full
  `SpectralProcessor::process_stereo_sample` (web off/on) benches — [[Benchmarks]].
- Still uncovered: `prepare_block` / param-snapshot cost (per block), DC blocker in
  isolation, and any block-level wall-clock CPU% measurement.

### 🟦 12. Editor `preset_bar` position coupled to magic constants
- `preset_bar` re-derives the bar rect by `cursor − (100 − 58)` to overlap `header`'s
  painted backdrop — fragile coupling; changing header height/layout breaks the bar
  silently (no assert). Code comments acknowledge the trick.
  See [[Preset System]].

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

## Candidate/unverified hypotheses (need reproduction before filing)

- Reautomation zipper on crossover sweeps (coefficients update instantly per block, no
  morph) — unmeasured. See [[Three-Band Crossover]].
- Inter-sample overs after the ±2.0 hard clamp at low buffer rates — unmeasured.
- Mono instances leave the right `ChannelProcessor` allocated-but-idle — wasteful only;
  no functional issue found.

## Related

[[Project Status]] · [[Documentation Discrepancy Log]] · [[Current Priorities]] ·
[[Bug Report]] (template)
