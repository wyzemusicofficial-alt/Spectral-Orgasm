# Spectral Orgasm — current project overview

## Executive summary

1. Spectral Orgasm is a Rust 2021, 3-band transient shaper by Wyz3Music, exported as CLAP and VST3 from one `cdylib` (`Cargo.toml:1-12`, `src/lib.rs:86-104,236-257`).
2. The live editor is `nice-plug-egui 0.4` + `egui 0.36`; no Slint code, `.slint` source, or `build.rs` exists in the source tree (`Cargo.toml:13-18`, `src/gui/`).
3. The DSP includes LR4 splits with high-split all-pass compensation, transient shaping, per-band gain and comb effects, Mix/Delta, audition routing and output protection (`src/dsp/chain.rs:194-297,530-595`).
4. Audio-to-analyzer transport is an 8192-slot `rtrb` SPSC queue; FFT work and drawing stay on the GUI thread (`src/lib.rs:58,221-231`, `src/spectrum.rs:1-91`, `src/gui/mod.rs:132-141`).
5. `cargo test` on this checkout passed 71 tests; 3 generator/sweep tests were ignored. `cargo clippy --all-targets -- -D warnings` passed (`tests/`, command run 2026-12-19).
6. `cargo fmt --all -- --check` failed with formatting diffs in multiple Rust files; CI does not run rustfmt (`.github/workflows/ci.yml:1-34`).
7. `process()` has no observed allocation, lock, logging or I/O path, but Web fade-out clears six 19,201-float buffers synchronously in the audio callback (`src/dsp/chain.rs:250-280`, `src/dsp/combfilter.rs:1-10,188-191`).
8. Source-level UI review found the gain mute badges show finite `-24.00` while host formatting says `-inf`, and slider track clicks do not have the documented click-to-jump handler (`src/gui/widgets.rs:51,330-370,411`, `src/params.rs:33-40`).
9. FL Studio manual checks remain pending and are the release gate; the latest handoff records release bundle and CLAP validation as passed at code tip `8b6e425` (`MANUAL_TESTS.md:50-90`, `docs/hardening/HANDOFF_PHASE0.md:48-56`).
10. Next: complete host checks, correct the two UI findings, then rebuild the release bundle and installer; after that follow proposals 03 → 01 → 05 → 04 (`docs/NEXT_MEGAPROMPT.md:78-89`, `docs/proposals/README.md:1-48`).

## Scope and evidence

This read-only review reflects branch `gui-neon` at `HEAD` on 2026-12-19. The reviewed recent range is `65bbb82..HEAD` (19 commits after the proposal index baseline), selected from `git log --oneline -20`; it is concentrated on hardening, solo/bypass, CLAP state, DSP tests, presets, and release notes. The latest source-changing commit in that range is `8b6e425`; the three later commits are documentation-only according to `docs/hardening/HANDOFF_PHASE0.md:49-55`.

The initial worktree had unrelated changes (`FINAL_REPORT.md` deleted and several untracked files). This review did not touch them. Only this directory was written. No bundle or installer build was run. GUI behavior was inspected from source, not through a live preview or a DAW; all runtime visual and host claims are marked **UNVERIFIED**.

## What the project is

The crate is a GPL-3.0-only Rust audio effect, crate version 0.1.0 and edition 2021. It implements `Plugin`, `ClapPlugin`, and `Vst3Plugin` for the same `SpectralOrgasm` type. The plugin declares mono and stereo layouts; the CLAP and VST3 export macros share one DLL (`Cargo.toml:1-12`, `src/lib.rs:35-58,86-104,236-257`). Vendor is `Wyz3Music`; the product descriptor is a 3-band transient shaper (`src/lib.rs:86-93,238-247`).

The context’s 21-value-box claim does not match the current UI call sites. Counting each rendered numeric badge gives 23: nine band knob pills, five utility-rack slider badges, and nine Web controls (`src/gui/mod.rs:911-978,1029-1073,1141-1199`; `src/gui/widgets.rs:290-315,393-411,790-835`). The 12 envelope multipliers are parameters but are not presented in the editor; current priorities call them automation-only (`src/params.rs:65-141,284-290`; `knowledge/04 - Development/Current Priorities.md:19-23,54-66`).

## Framework and current editor

`Cargo.toml` resolves `nice-plug 0.3`, `nice-plug-egui 0.4`, and `egui 0.36`, and patches nice-plug to the local vendor copy. `src/lib.rs` calls `create_egui_editor`; `src/gui/mod.rs` implements `NiceEguiApp` and is the active editor. There are no tracked `build.rs` or `.slint` source files. Slint files found under `target/**/out/truce-slint-build` are generated dependency build artifacts, not this crate’s live UI. The old SVG arc large-arc-flag issue is not present in this renderer: `src/gui/widgets.rs:106-128` draws a sampled egui line arc using `sin`/`cos`, not SVG path flags. (Cargo and source inspection; legacy README and Slint-era notes are not authoritative.)

The layout is a scrollable 1180×820 logical window with a header/preset bar, three band cards, analyzer, utility rack, Web controls, Advanced controls, and footer. It uses custom egui painting, not a web stack (`src/gui/mod.rs:20-27,132-230`; `knowledge/05 - UI and Design/UI Overview.md`).

## Architecture and data flow

```text
Host parameters / ParamSetter
        │ atomics (47 stable IDs)
        ▼
SpectralOrgasm::process() ── block snapshot ──► SpectralProcessor::prepare_block()
        │                                            │
        │ audio frames                               ▼
        ├── mono ─────────────────────────────► ChannelProcessor
        └── stereo ───────────────────────────► left + right ChannelProcessor
                                                     │
          input gain → sanitize/DC → LR4 3-band + high-split all-pass
          → per-band transient shaping/gain → Web combs → solo/bypass routing
          → Mix or Delta → output gain → optional ±1 clip → final ±2 ceiling
                                                     │
        output mono mix / mono sample ◄──────────────┘
        │
        ▼
 rtrb SPSC (8192 floats; drop on full; no blocking)
        │ GUI consumer
        ▼
 SpectrumAnalyzer::process_fft() → 2048-point Hann FFT → `db_bins`
        │
        ▼
 analyzer and crossover drawing, repaint requested at 16 ms intervals
```

The graph is evidenced by `src/lib.rs:58,137-234`, `src/dsp/chain.rs:13-66,68-97,194-297,445-595`, `src/spectrum.rs:14-91`, and `src/gui/mod.rs:132-141`. `SharedPresetManager` uses a mutex for GUI preset operations; it is not shared with the audio thread (`src/gui/mod.rs:53-80`; `src/presets.rs` and `knowledge/02 - Architecture/Threading and Real-Time Safety.md`). Parameter edits go through `ParamSetter` begin/set/end calls in `src/gui/widgets.rs:37-48,290-315,418-494`.

### Audio-thread review

- **Allocation and locks:** no allocation, `Mutex`, file/network I/O, or logging was found in `SpectralOrgasm::process()` or the called DSP sample functions. `ProcessingValues` is a stack snapshot, and comb buffers are allocated at construction (`src/lib.rs:137-234`; `src/dsp/chain.rs`; `src/dsp/combfilter.rs:29-55`). `tests/rt_alloc.rs` checks the processor after warm-up, including hostile input, gain sweeps, Web toggles, and crossover changes; it does not wrap the plugin’s buffer iteration and analyzer push (`tests/rt_alloc.rs:110-304`; `knowledge/02 - Architecture/Threading and Real-Time Safety.md`).
- **Bounded work:** host sample iteration is block-sized; DSP loops are fixed-band operations. The analyzer’s GUI-side consumer drains a ring with fixed capacity 8192. Web fade-out is the notable callback spike: each channel clears three vectors of length 19,201 in one sample call after the fade, so stereo can zero 115,206 floats (460,824 bytes, about 0.44 MiB) at once. This is bounded and allocation-free, but no duration or audio-drop test covers the event (`src/dsp/chain.rs:250-280`; `src/dsp/combfilter.rs:1-10,188-191`).
- **Numerics and denormals:** input×gain and filter state are checked for non-finite values; transient, biquad, comb and final output paths have finite checks/clamps. Biquad/DC states flush small values, and nice-plug’s `unsafe_flush_denormals` feature is enabled (`Cargo.toml:14`; `src/dsp/chain.rs:209-231,558-601`; `src/dsp/biquad.rs:153-179`; `src/dsp/transientshaper.rs`). Existing tests cover invalid/overflow recovery, exact mute, finite/clamped outputs and denormal-related protection (`tests/dsp_correctness.rs`, `tests/robustness.rs`).
- **Smoothing and reconfiguration:** gains use a shared 10 ms ramp, routing uses 15 ms ramps, Web uses 10 ms, comb delay glides over 20 ms, and nice-plug FloatParams declare smoothing for continuous controls (`src/dsp/chain.rs:530-595,608-616`; `src/params.rs:330-425`). Crossover coefficients are updated per block without interpolation; audible zipper risk remains unverified (`src/dsp/chain.rs:445-527`; `knowledge/04 - Development/Known Bugs and Technical Debt.md:151-`). `activate()` propagates the host sample rate to DSP and an atomic GUI value; process iterates the provided frames without a fixed block-size assumption (`src/lib.rs:120-135,137-234`).
- **State/formats/latency:** parameter IDs are stable `#[id]` strings; one shared params type and plugin implementation export both formats (`src/params.rs:65-327`; `src/lib.rs:236-257`). The vendored CLAP wrapper bounds state reads and requests a host rescan after restore (`vendor/nice-plug-0.3.0/PATCHES.md`; `vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs`). CLAP validation was recorded as 33 success / 0 failed / 0 warnings / 11 skipped; VST3 project reopen/automation parity remains **UNVERIFIED** pending host checks (`docs/hardening/HANDOFF_PHASE0.md:48-56`; `MANUAL_TESTS.md:50-90`). No explicit latency reporting was found; current source does not implement the oversampling proposal (`src/lib.rs`, `docs/proposals/04-oversampling.md`).

## Current state

| Area | State | Evidence |
|---|---|---|
| DSP hardening phases 0–8 | Reported complete; current DSP and tests include invalid-input recovery, Web transition clearing, deterministic preset recall, crossover compensation, gain mute/ramp, CLAP state fixes and RT allocation checks. | `PROGRESS.md:1-156`; `docs/hardening/HANDOFF_PHASE0.md:48-56`; recent commits `fa9c6c0` through `8b6e425`. |
| Neon GUI phase 5 | Reported complete in the GUI log; source is live egui. Phase 5 records typography, palette, and widget seams, while a 150% preview check is documented. Current source review adds two specific widget findings below. | `knowledge/05 - UI and Design/Spectral Orgasm - GUI Neon Log.md:145-174`; `src/gui/`. |
| Automated verification | Current run: `cargo test` 71 passed, 3 ignored; clippy clean. `cargo fmt --all -- --check` fails with formatting diffs. | This review run; test inventory in `tests/` and inline `#[cfg(test)]` modules. |
| Host validation | CLAP validator was recorded green; FL Studio manual checks remain pending, including phase-0 behavior and solo/bypass. | `docs/hardening/HANDOFF_PHASE0.md:48-56`; `MANUAL_TESTS.md:50-90`. |
| Release bundle | Handoff records fresh CLAP/VST3 bundle at 2026-12-19 10:57:12Z for code tip `8b6e425`; source has no code change after that tip. This review did not rerun it. | `docs/hardening/HANDOFF_PHASE0.md:48-55`. |
| Installer | Existing artifacts are reported in project docs; current installer has not been rebuilt for an owner-confirmed release in this review. | `installer.iss:1-60`; `knowledge/07 - Build and Release/Installer and Distribution.md`. |
| Proposals | Proposal 02 (solo/bypass) is implemented. Proposals 03, 01, 05, 04 remain in that order. | `docs/proposals/README.md:1-48`; `docs/NEXT_MEGAPROMPT.md:78-89`. |
| Prompt source | `docs/hardening/MEGAPROMPT.md` still says “PENDING PASTE”; `docs/NEXT_MEGAPROMPT.md` explicitly says not to invent its missing content. | `docs/hardening/MEGAPROMPT.md:1-14`; `docs/NEXT_MEGAPROMPT.md:539-542`. |

The “33 passing tests” statement is historical, from the 2026-12-10 section of `knowledge/00 - Dashboard/Project Status.md:27-36`; it is superseded by later status entries and this run’s 71 passing tests. `docs/NEXT_MEGAPROMPT.md:46` and the pre-existing, untracked `docs/PROJECT_OVERVIEW.md:59,353` still say 41 tests, so they are also stale against the latest handoff and this run. `knowledge/04 - Development/Known Bugs and Technical Debt.md:71-78` retains a red “Editor reopen likely panics” heading, but its own text marks the claim refuted. Older docs also contain stale Slint-era descriptions and claims that git history is unavailable; source and `git log` were available during this review. Do not use those historical claims as current state.

## Top risks (ranked)

1. **Release remains blocked on human host checks.** The manual checklist is explicitly pending for FL Studio and both plugin formats where available; passing unit tests cannot establish real host save/restore, automation, buffer, GUI resize, or audible transient behavior (`MANUAL_TESTS.md:1-90`).
2. **Audio callback work spike on Web disable.** A completed fade clears all six maximum-sized comb histories synchronously. This is finite but the RT allocation tests do not measure worst-case callback time (`src/dsp/chain.rs:250-280`; `src/dsp/combfilter.rs:1-10,188-191`; `tests/rt_alloc.rs:222-304`).
3. **Mute value is represented inconsistently in the plugin UI.** DSP maps the minimum exactly to zero, and the host formatter says `-inf`; the plugin badge formats raw `FloatParam::value()` to two decimals, so its likely visible readout is `-24.00`. **UI runtime confirmation UNVERIFIED** (`src/params.rs:23-40,330-343`; `src/gui/widgets.rs:51,393-411`).
4. **Slider interaction contradicts its contract.** `slider()` documents click-to-jump, but only handles `double_clicked` and `dragged`; a simple click has no setter call (`src/gui/widgets.rs:330-370`).
5. **Large modules are expensive to change.** `src/gui/mod.rs` is 1,311 lines, `src/gui/widgets.rs` 1,117, and the recent hardening test file `tests/dsp_correctness.rs` is 2,098. The test file crossed 1k during the reviewed range; GUI files are older structural debt. See [quality review](quality-review.md) and [architecture candidates](architecture-candidates.md).
6. **CI skips pushes to the active branch.** Push triggers list only `main` and `hardening`; `gui-neon` needs a pull request or manual dispatch to receive these checks (`.github/workflows/ci.yml:1-6`).
7. **Formatting is not enforced.** The formatter check fails on the current tree and CI omits rustfmt; clippy is clean but does not replace formatting (`.github/workflows/ci.yml:1-34`; this review run).
8. **UI coverage is narrow.** Widget tests cover four knob input cases; there are no UI tests for slider click, `-inf` presentation, keyboard/focus, extreme text, 200% zoom, or analyzer gestures (`src/gui/widgets.rs:838-1117`; `src/gui/analyzer.rs:536-570`).
9. **Documentation has contradictory age layers.** The current status has the new 71-test count, but older paragraphs, old README content, stale issue headings, the installer header, and the pending megaprompt still contradict live facts (`knowledge/00 - Dashboard/Project Status.md`; `knowledge/04 - Development/Known Bugs and Technical Debt.md:69-79`; `installer.iss:1-5`).

## Release-gate checklist before rebuilding the installer

- [ ] Run `MANUAL_TESTS.md` in FL Studio, recording host version, format, sample rate and buffer size. Cover lifecycle, scale/resize, Web delay/toggle, DC blocker/clip, mono/stereo, Phase 0 gain/mix/crossover behavior and solo/bypass (`MANUAL_TESTS.md:10-90`).
- [ ] Specifically resolve the checklist’s “type `-inf`” step: current plugin value badges are painted and draggable, not numeric text inputs. Verify the host parameter text path separately; do not record plugin-editor typing as passed (`src/gui/widgets.rs:271-315`; `src/params.rs:33-57`).
- [ ] Correct the gain badge and slider-click issues before release, then re-run relevant GUI checks. These are source findings; no runtime render was performed (`src/gui/widgets.rs:51,330-370,393-411`).
- [ ] Re-run `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --all -- --check`; resolve the formatter differences in a code-change pass. This review ran the first two successfully and observed fmt failure.
- [ ] Build the shipping artifacts with `cargo xtask bundle spectral_orgasm --release` (never plain `cargo build` as the deliverable); verify `target/bundled/` and `target/release/spectral_orgasm.dll` timestamps are newer than the final source (`knowledge/07 - Build and Release/Build Guide.md`; root `AGENTS.md`). Latest recorded bundle is for code tip `8b6e425`, so rebuild if any source changes are made.
- [ ] Compile `installer.iss` in Inno Setup only after the bundle gate; verify output `installer_output/Spectral Orgasm Setup.exe`, installed CLAP/VST3 paths, and version `0.1.0` (`installer.iss:7-19,36-47`). Its header still says `cargo build` creates legacy `*_clap.dll` / `*_vst3.dll`; the actual `[Files]` entries use `target\release\spectral_orgasm.dll` (`installer.iss:1-5,36-40`).
- [ ] Verify installation/load, state save/restore, automation, and reopened project in CLAP and VST3 hosts. CLAP validator evidence is not VST3 host evidence (`docs/hardening/HANDOFF_PHASE0.md:48-56`; `MANUAL_TESTS.md:50-90`).

## Recommended next five actions

1. **Complete the FL Studio hand-test matrix and record results — M.** Motivated by the release blocker and the UI skills’ rule to mark unrendered/runtime behavior unverified; tests already cover DSP properties but not host behavior (`MANUAL_TESTS.md:50-90`; `ui-review.md`).
2. **Fix the gain badge and track-click behavior, then run a focused GUI check — S.** Motivated by `break-ui` worst-case/zero-state review and the direct code contract mismatch in `src/gui/widgets.rs:51,330-370,393-411`.
3. **Re-run the release bundle and compile the installer — S.** Motivated by the build guide’s shipping contract and the codebase-review release gate; do this after actions 1–2 so the installer contains the verified source (`knowledge/07 - Build and Release/Build Guide.md`; `installer.iss:36-40`).
4. **Implement proposal 03, soft clip/limiter — M.** This is next in the project’s explicit sequence; the architecture and quality reviews both favor keeping the new DSP stage behind a clear per-block parameter snapshot and testing its transfer function (`docs/proposals/03-soft-clip-limiter.md`; `docs/NEXT_MEGAPROMPT.md:78-89`).
5. **Implement proposal 01 and expose its envelope controls — L.** Motivated by UI-review’s finding that 12 current envelope multipliers are host-only and by the architecture candidate to deepen per-band state/update locality (`knowledge/04 - Development/Current Priorities.md:54-66`; `docs/proposals/01-envelope-multipliers.md`; [architecture candidates](architecture-candidates.md)).

After these five, keep the specified order: proposal 05 (stereo detection), then proposal 04 (oversampling). Proposal 04 has latency-reporting and resampling implications and should remain last (`docs/NEXT_MEGAPROMPT.md:78-89`; `docs/proposals/04-oversampling.md`).

## Companion reports

- [Architecture deepening candidates](architecture-candidates.md) and [visual HTML report](architecture-report.html)
- [Strict quality review](quality-review.md)
- [Plugin UI review](ui-review.md)
- Rust-only lint note: no JavaScript/TypeScript or oxlint/eslint config was found; see `quality-review.md`.
