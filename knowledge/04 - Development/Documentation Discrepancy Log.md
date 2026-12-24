---
title: Documentation Discrepancy Log
role: development
verification: verified
verified_on: 2026-11-10
sources: [README.md, Spectral_Orgasm_MEMORY.md, PROMPT_FOR_NEXT_AGENT.md, gui_redesign2.md, src/spectral-orgasm-redesign-prompt.md, nih-plug-build-inspired-export-instructions.md, .cargo/config.toml, installer.iss, src/gui/mod.rs]
---

# Documentation Discrepancy Log

Places where **repo Markdown/comments contradict the actual code**. Verified 2026-11-10.
Source code is always right; this log explains why older docs must not be trusted blindly.
When you fix a doc, move its row to ✅ Resolved.

| # | File | Claims | Reality (verified) | Severity |
|---|---|---|---|---|
| 1 | `README.md` (top, GUI, DSP sections) | Built with `Slint 1.16.1` + `slint-baseview 0.1` + `plotters` spectrum; window `1280×1080`, canvas `1216×220`; palette `ui/palette.slint`; refs `src/gui.rs` | Stack is **`nice-plug-egui` 0.4 + `egui` 0.36**; window **1180×820**; analyzer panel **330 px**; theme lives in `src/gui/theme.rs`; no `ui/` dir, no `src/gui.rs`, no `build.rs`, no slint/plotters deps | 🟥 high (misleads every new reader) |
| 2 | `Spectral_Orgasm_MEMORY.md` | Slint `=1.16.1` pinned, `slint-build` in `build.rs`, `assert_no_alloc` in dev-deps, `ringbuf 0.3`, `plotters` RGB buffer, criterion 0.7, `.cargo/config.toml` "xtask alias removed" | No slint/build.rs/assert_no_alloc/ringbuf/plotters anywhere; ring buffer is **`rtrb 0.3.5`**, criterion **0.8.2**, xtask alias **exists** (`cargo xtask = run --manifest-path xtask/Cargo.toml`) | 🟥 high (claims to be auto-loaded core context!) |
| 3 | `PROMPT_FOR_NEXT_AGENT.md` | Task: "add `preset_bar` … needs `rfd` if not present" | `preset_bar` **implemented and wired**; `rfd 0.14` present in Cargo.toml | 🟨 finished task still presented as pending |
| 4 | `gui_redesign2.md` | Redesign to perform: custom knobs, integrated spectrum panel, dark frames; colors Low `#00B4D8`, Mid `#9D4EDD`, High `#FF4D6D`; mentions nih_plug_egui | All delivered in `src/gui/` (actual accents: `#38BDF8`/`#C084FC`/`#F87171`) | 🟦 historical; keep as record, don't re-execute |
| 5 | `src/spectral-orgasm-redesign-prompt.md` | Slint restyle instructions (`.slint` files, `nice-plug-slint`, femtovg) | Entirely obsolete: no `.slint` files exist; UI is egui | 🟦 historical |
| 6 | `nih-plug-build-inspired-export-instructions.md` | Written as forward-looking caution re: nih-plug vs nice-plug | **Still valid and authoritative** for build discipline; but §2's facts (no build.rs, egui GUI) are correct — this file is the *accurate* one | ✅ keep (it anticipated the egui stack) |
| 7 | `.cargo/config.toml` comment | "CLAP: target/release/spectral_orgasm_clap.dll → install as .clap; VST3: …_vst3.dll" | Current pipeline bundles from **`spectral_orgasm.dll`** (xtask explicitly calls the `*_clap/_vst3.dll` names "legacy, ignored") | 🟦 comment-only |
| 8 | `installer.iss` header comment | "Prerequisites: cargo build --release (produces *_clap.dll / *_vst3.dll)" | `[Files]` sources are **`target\release\spectral_orgasm.dll`** — works; comment stale | 🟦 comment-only |
| 9 | `README.md` (Installer section) | "It expects `target\bundled\` artifacts" | `installer.iss` reads **`target\release\spectral_orgasm.dll`**, not `target\bundled/` | 🟨 wrong instructions |
| 10 | `README.md` (GUI) | "Slint TouchArea vertical drag = egui drag equivalent" | Pure egui drag handling in `widgets.rs` | 🟦 stale |
| 11 | `src/gui/mod.rs` `advanced_body` caption | "Protection stages, applied at the output." | DC blocker runs **before** the crossover (input side); only Safety Clip is output-side | 🟨 wrong in-product text → [[Known Bugs and Technical Debt]] #3 |
| 12 | `Spectral_Orgasm_MEMORY.md` (workspace layout) | Describes sibling folders (`nih_plug template/`, ResoVoid) as part of this context | Those are **sibling projects** outside this repo — irrelevant/misleading inside it | 🟦 scope drift |

## ✅ Resolved

**2026-12-10 (branch `hardening`):** rows 1, 2, 7, 9, 10 and 11 are fixed in source.

- `README.md` now describes nice-plug 0.3 + nice-plug-egui 0.4 + egui 0.36, the 1180×820
  editor, `src/gui/analyzer.rs` / `theme.rs`, the egui palette, and the `target/bundled/`
  installer flow.
- `Spectral_Orgasm_MEMORY.md` now documents the single-cdylib bundle, `rtrb 0.3.3`,
  criterion 0.8.2, the egui editor and the RT-allocation test; the spectral_orgasm
  sections no longer mention Slint/plotters/assert_no_alloc.
- `.cargo/config.toml` comment now describes `cargo xtask bundle`.
- `src/gui/mod.rs` caption now reads "DC blocker at input • safety clip at output".

Rows 3–5 are intentionally retained as historical records (finished/historical prompts).
Row 8 (`installer.iss` header) was left for the owner because the installer script was not
in scope for the hardening pass.

**2026-12-12 (branch `gui-neon`, Phase 4):** the UI vault notes were re-verified after the
neon restyle.

- [[UI Overview]]: one 48 px header row with the preset strip inside it, `J-HYE` subtitle,
  `BG_TOP`/`BG_BOTTOM` gradient + scanlines, footer rule/tick, explicit preset rect
  (tech-debt #12 resolved).
- [[Theme and Widgets]]: `HUD_RADIUS` / `BG_INSET_HOT` and the neon token/helper set;
  `KNOB_SIZE 76`, `BAND_CARD_H 168`.
- [[Preset System]] and [[Analyzer Interaction]]: HUD frames, `glow_stroke` curves, handle
  bloom, LR2 caveat removed.
- [[Project Status]]: GUI-scale clamp corrected to 50–200 %.

**2026-12-18 (branch `gui-neon`, Phase 0 DSP correctness):**

- [[Three-Band Crossover]] corrected: the analyzer now evaluates the real
  `BiquadCoeffs` LR4 response (`src/gui/analyzer.rs`), not the old hand-written `1/(1+r²)`
  approximation; the note now also documents D5 low-band all-pass compensation.
- [[Audio Signal Flow]], [[Web Mode Comb Filter]], [[Parameter Architecture]] and
  [[Preset System]] updated for D1/D2/D3/D4/D5/D6 and P1/GAIN M behaviour.
- [[Testing Overview]] updated for 71 passing tests (3 ignored), `dsp_correctness.rs`,
  expanded `rt_alloc.rs`, regenerated golden matrix (704 changed / 176 identical), and
  corrected-path benches.
- [[Project Status]], [[Current Priorities]] and [[Known Bugs and Technical Debt]]
  refreshed for the Phase 0 fixes; root stale files listed in rows 1–5 remain historical
  and are not to be trusted as current (see AGENTS.md §4).

**2026-12-20 (branch `gui-neon`, remediation Phase 3):**

- [[Testing Overview]] and [[Project Status]] updated for the split of
  `tests/dsp_correctness.rs` into six `tests/dsp_*.rs` binaries plus `tests/common/mod.rs`
  (same 24 test names, 23 pass + 1 ignored `full_sweep`; 77 passed / 0 failed / 3 ignored).
- Historical entries in `PROGRESS.md:144`, `docs/bench_after.md:91`,
  `PHASE0_DEEPSEEK_PROMPT_v2.md` and `docs/prompts/PHASE0_DEEPSEEK_PROMPT.md` still name
  `--test dsp_correctness` for the release sweep; the current command is
  `cargo test --release --test dsp_crossover_sum full_sweep -- --ignored --nocapture`.
  ADR-0011/0012 `sources:` keep the old filename as historical provenance.

**2026-12-20 (branch `gui-neon`, remediation Phase 4):**

- [[Audio Signal Flow]], [[Threading and Real-Time Safety]], [[Codebase Architecture]],
  [[Parameter Architecture]], [[Web Mode Comb Filter]] and [[Transient Shaper]] updated for
  the `src/dsp/band.rs` pairing (`BandValues`/`BandState`), `ProcessingValues.bands`,
  `ChannelProcessor.bands` and the shared `finalize_sample`.
- [[Web Mode Comb Filter]] also corrected two stale claims found while verifying:
  comb count is **6** (2 channels × 3 bands, ≈ 450 KiB), not 12 ≈ 900 KB; and the comb
  integration runs through `SpectralProcessor::prepare_block` →
  `ChannelProcessor::apply_block` → `BandState::apply_block`, with per-band `web_mix`
  blending during the 10 ms fade (the old text said `prepare_block` and "only when
  `vals.web_mode`").
- [[Project Status]] and [[Current Priorities]] refreshed for Phase 4 (golden hashes
  byte-identical, `chain.rs` 719 lines, 77 passed / 0 failed / 3 ignored, bundle rebuilt
  `2026-12-20T11:32:14Z`).

**2026-12-21/22 (branch `gui-neon`, remediation Phase 8):**

- `docs/proposals/01-envelope-multipliers.md` marked implemented (was "proposal, not
  implemented"); the old counts/line references are historical proposal text.
- [[Project Status]], [[Current Priorities]], [[Benchmarks]], [[Testing Overview]] and
  `MANUAL_TESTS.md` updated for 54 params, 95 passing tests, 15 bench cases, 1000 golden
  cases, pointer-click focus/keyboard widgets and bundle `2026-12-22T04:47:27Z`.

**2026-12-22 (branch `gui-neon`, remediation Phase 9):**

- `docs/overview/REMEDIATION_PLAN.md` Phase 9 lists "`src/params.rs` (3 additive IDs)" — a
  typo that would imply 57 params. The proposal 05 §3 table and `docs/NEXT_MEGAPROMPT.md`
  both specify **two** additive parameters (54 → 56: `stereo_mode`, `stereo_link`); the
  implementation ships two and no third parameter was invented. The plan text is left as
  written (historical record).
- `docs/proposals/05-stereo-mid-side.md` marked implemented with §9 notes; the old line
  references in §§1–4 are historical (written against the 41-param tree).
- [[Project Status]], [[Current Priorities]], [[Benchmarks]], [[Testing Overview]],
  [[Feature Inventory]], [[Known Bugs and Technical Debt]], `PROGRESS.md`, `docs/bench_after.md`,
  `MANUAL_TESTS.md` and `Logs.MD` updated for 56 params, 103 passing tests, 17 bench cases,
  1080 golden cases and bundle `2026-12-22T08:00:33Z`.
- `docs/bench_after.md` and `Logs.MD` now carry Phase 9 entries; earlier remediation phases
  1–8 were recorded in [[Project Status]]/[[Current Priorities]] but not appended there by
  their sessions (historical omission, no code impact).

**2026-12-22 (branch `gui-neon`, remediation Phase 10):**

- `docs/proposals/04-oversampling.md` was written against the 41-parameter tree: its
  "param count 41 → 42" / `src/presets.rs` / `src/gui/widgets.rs` / line references are
  historical. Implementation ships one additive `oversample` IntParam (56 → 57) and keeps
  `PRESET_VERSION` 1. Its `CombFilter::reset()` description (`buffer.fill(0.0)`) is stale:
  reset uses O(1) `invalidate_history()` (ADR-0012); comb buffers are now per-instance
  capacity, not fixed 19,201, and comb count is 6 (3 bands × 2 channels).
- Proposal §7.2 measurement probe corrected in `docs/oversampling_measurement.md`:
  6.3 kHz = 44.1/7 folds aliases onto harmonics (non-harmonic energy at FFT floor), and a
  peak −1 dBFS sine never reaches the default ±1 hard clip; gate uses 6.173 kHz at
  −1 dBFS RMS. Also records the internal 1.8 ceiling + host ±2.0 clamp deviation from §4.
- `docs/overview/REMEDIATION_PLAN.md` Phase 10 refers to the nice-plug API as "vendor/
  nice-plug-0.3.0 ... verified in the proposal"; `ProcessContext::set_latency_samples` is
  `&self, u32` and returns `()` (verified in vendor + registry core 0.3.0). The CLAP wrapper
  needed a third documented vendor patch (latency callback only from `activate`); see
  `vendor/nice-plug-0.3.0/PATCHES.md` §3 and [[ADR-0016 Oversampling and Latency Reporting]].
- `tests/fixtures/clean-v1.json` remains 41 keys; P1 recall now emits **57** balanced
  gestures (Phase 9's note said 56).
- `knowledge/04 - Development/Known Bugs and Technical Debt.md` #5 severity marker changed
  to 🟦; RT allocation test count now 4.

## Policy (see [[Vault Conventions]])

- Never copy a claim from files 1–5, 7–11 into new docs without checking `src/` first.
- The vault (this `knowledge/` folder) is maintained as the corrected source of truth.
- If a stale file gets fixed, tick the row here and set its `verified_on`.

## Related

[[Documentation Workflow]] · [[Known Bugs and Technical Debt]] #7 · [[Agent Guide]]
