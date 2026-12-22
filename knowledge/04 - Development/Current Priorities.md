---
title: Current Priorities
role: development
verification: derived
verified_on: 2026-12-22
sources: [docs/overview/REMEDIATION_PLAN.md, PROMPT_FOR_NEXT_AGENT.md, gui_redesign2.md, target/, installer_output/, src/, tests/, benches/dsp_benchmarks.rs, MANUAL_TESTS.md]
---

# Current Priorities

> **Hardening pass - 2026-12-10 (branch `hardening`).** Priorities 1, 3, 4, 5 and 7 below
> are done: README/MEMORY refreshed, Windows CI added, editor-reopen claim refuted,
> analyzer curves corrected, RT-allocation test added and `mod.rs.bak`/empty-file junk
> removed. **2026-12-12:** comb delay is now fractional, interpolated and glided, with a
> 19 201-sample buffer covering 50 ms @ 384 kHz ([[ADR-0008 Interpolated Smoothed Comb
> Delay]]); priority 4 is closed. DAW/UI checks live in `MANUAL_TESTS.md`. See crate-root
> `PROGRESS.md` and `READOUT_VERIFICATION.md`.
>
> **Post-hardening feature - 2026-12-15.** Proposal 02 (per-band solo/bypass) is
> implemented: six bool parameters, a 15 ms routing crossfade, S/B chips in the band
> cards, 47 parameters total, 41 tests passing at that commit. See
> [[ADR-0010 Per-Band Solo and Bypass Routing]] and
> `docs/proposals/02-band-solo-bypass.md` §10. The remaining proposals are still
> unimplemented; priority 6 below (GUI for the 12 envelope multipliers) is the
> oldest open usability gap.
>
> **Phase 0 DSP correctness - 2026-12-18.** All six Phase 0 DSP defects are fixed by
> default under owner SOUND A / PRESET P1 / GAIN M (see
> [[ADR-0011 Phase 0 DSP Correctness Hardening]] and `docs/hardening/HANDOFF_PHASE0.md`):
> flat all-pass three-band sum, phase-matched Mix/Delta reference, true-mute gain minimum
> (`-inf`) with a shared 10 ms ramp, 10 ms Web fade + clean comb buffers, deterministic
> P1 preset recall, and invalid-sample recovery. Golden hashes regenerated in a dedicated
> commit; `cargo test`: **71 passed / 0 failed / 3 ignored**. Next DSP work (soft-limiter
> phase) is intentionally paused; owner FL Studio manual testing passed on 2026-12-19 for
> tested build `3b7e950` (44.1/48 kHz, buffer 2048, VST3; see `MANUAL_TESTS.md`), while the
> current post-review bundle's manual delta retest remains UNVERIFIED. Soft-limiter work
> has not started.

> **Post-Phase-0 review fixes - 2026-12-19.** `docs/overview/` review actions applied:
> O(1) comb history invalidation replaces the Web-off full-buffer clear
> ([[ADR-0012 O(1) Comb History Invalidation]]), gain slider badges show `-inf` at minimum,
> slider click jumps to pointer, and CI enforces `cargo fmt --all -- --check` on `gui-neon`
> as well. Remediation Phase 3 (2026-12-20) split `tests/dsp_correctness.rs` into
> topic-focused files under `tests/` with shared helpers in `tests/common/mod.rs` (test
> names/count unchanged). Remediation Phase 4 (2026-12-20) delivered the per-band pairing
> (`src/dsp/band.rs`: `BandValues`/`BandState`, `ProcessingValues.bands` and
> `ChannelProcessor.bands`) and shared mono/stereo `finalize_sample`; golden hashes stayed
> bit-identical and `chain.rs` dropped from 876 to 719 lines. Phase 5 (2026-12-20) moved
> preset-strip state to `src/gui/preset_bar.rs` (`PresetBarState`), GUI-scale-menu state
> to `src/gui/scale_menu.rs` (`ScaleMenuState`) and split `src/gui/widgets.rs` into
> `src/gui/widgets/`; `src/gui/mod.rs` shrank from 1,361 to 768 lines with behaviour
> unchanged. Verification and bundle rebuild done; later phases remain in
> `docs/overview/REMEDIATION_PLAN.md`. Phase 6 (2026-12-21) added instant pointer-down
> paint states to every painted control, ellipsized long preset names in the dropdown/list,
> switched the scroll bar to a solid gutter-reserving style, and recorded preview-harness
> runtime checks in `MANUAL_TESTS.md`; fmt/clippy clean, **77 passed / 0 failed / 3
> ignored**, golden hashes unchanged, bundle rebuilt (7,764,208 B). The interactive FL
> Studio pass on the Phase 6 build is still **UNVERIFIED** (owner).
>
> **Remediation Phase 7 - 2026-12-21 (Proposal 03 soft clip/limiter).** Added an opt-in
> memoryless soft-knee safety clip behind `safety_clip`: 4 parameters
> (`clip_soft`, `clip_threshold`, `clip_knee`, `clip_ceiling`) bring the total to
> **51 (40 float + 11 bool)**; hard clamp / knee 0 stays bit-identical and golden hashes
> are unchanged. Advanced panel row 2 exposes Soft Clip + Threshold/Knee/Ceiling, disabled
> while Safety Clip is off. Presets write the 4 keys and old 41-key v1 presets load with
> clip defaults; `src/presets.rs` split into `src/presets/{mod,format,manager}.rs`.
> `cargo fmt`/clippy clean, **82 passed / 0 failed / 3 ignored**, preview verified at
> 100 %/150 %, bundle rebuilt `2026-12-21T03:57:59Z` (7,778,816 B, SHA-256
> `8F958AB22B4863E6…`). See [[ADR-0013 Soft Clip Limiter Stage]]; the interactive FL
> Studio pass on this build remains **UNVERIFIED** (owner).
>
> **Remediation Phase 8 - 2026-12-21 (Proposal 01 + U-4 envelope shaping).** Added three
> additive global envelope controls (`env_time_scale` 0.25-4x / `env_slow_scale` 0.5-4x /
> `env_curve` 0-1) bringing the total to **54 (43 float + 11 bool)**. Defaults `1.0 / 1.0 /
> 0.0` are bit-identical: existing golden hashes unchanged, 3 new golden configs add 120
> cases (1000 total); `env_times` keeps the legacy product order and `env_curve == 0`
> copies the raw follower pole coefficients bit-for-bit (per-sample `process` stays the
> original branch-free expression; an in-loop blend branch cost ~60 ns in the full-chain
> bench and was replaced by block-rate effective coefficients). A new **ENVELOPE SHAPING** accordion
> (closed by default, between the rack and Web Mode Controls) exposes the 3 global sliders
> and the 12 per-band multipliers grouped by band, closing U-4; sliders, toggles and
> accordion headers take keyboard focus on pointer click as well as Tab and paint a visible
> outline (sliders Arrow/Shift+Arrow/Home/End with an arrow-key focus lock filter, toggles
> and headers Space/Enter). Presets write the 3 keys and old 41-key v1 presets restore
> defaults via P1 (`PRESET_VERSION` stays 1). `cargo fmt`/clippy clean, **95 passed / 0
> failed / 3 ignored**, preview verified at 100 % (open, click-jump, focus ring, arrow/Home/
> End, Space toggle), golden 1000 cases green, 15-case bench (curve1 10.71 ns vs 10.70 ns),
> bundle rebuilt `2026-12-22T04:47:27Z` (7,794,688 B, SHA-256 `76EC534B8C77BC26…`). See
> [[ADR-0014 Global Envelope Shaping]]; the interactive FL Studio pass on this build
> remains **UNVERIFIED** (owner).
>
> **Remediation Phase 9 - 2026-12-22 (Proposal 05 stereo detection modes).** Added two
> additive parameters (`stereo_mode` `IntParam` 0 Independent / 1 Linked / 2 Mid-Side,
> default 0; `stereo_link` 0-100 %, default 0.0) bringing the total to **56 (44 float +
> 11 bool + 1 int)**; independent + link 0 is bit-identical (all 1000 pre-Phase-9 golden
> hashes unchanged, 2 new configs add 80 cases = 1080). Linked shares a preallocated
> `LinkedDetector` mid signal via envelope blend; mid/side encodes M/S into the two
> processors and decodes wet + raw reference before `finalize_sample`; mono unchanged,
> invalid mode falls back to independent, `stereo_link` inert outside Linked. GUI Advanced
> body 64 → 90 px with row 3 STEREO DETECTION segmented selector + Link slider; presets
> gain `ParamValue::Int` (`PRESET_VERSION` stays 1, P1 emits 56 gestures). `cargo
> fmt`/clippy clean, **103 passed / 0 failed / 3 ignored**, 17-case bench (linked_100
> 436.34 ns, mid_side 203.63 ns, independent 295.87 ns), clap-validator 33/0/0/11, preview
> smoke pass, bundle rebuilt `2026-12-22T08:00:33Z` (7,825,920 B, SHA-256
> `9368536F9B7493D0…`). See [[ADR-0015 Stereo Detection Modes]]; the interactive FL
> Studio pass on this build remains **UNVERIFIED** (owner). **Phase 10 (proposal 04
> oversampling/latency) is NOT started; stop before it.**

> **Remediation Phase 10 - 2026-12-22 (Proposal 04 oversampling + latency).** Added
> `oversample` `IntParam` (Off/2x/4x, default Off, non-automatable) → **57 params (44 float
> + 11 bool + 2 int)**. New `src/dsp/oversample.rs` (65/33-tap Kaiser half-band stages,
> fixed rings); whole chain runs at fs × factor, off bit-identical; latency 32/40 host
> samples reported on change; 768 kHz internal cap; comb buffers reserved in
> new()/activate(); internal ceiling 1.8 while oversampling + host ±2.0. ADR-0016 and third
> vendored nice-plug CLAP latency patch. Measurement gate passed (non-harmonic energy
> +17.04/+29.76 dB safety clip, +15.59/+25.95 dB Web at 2x/4x; see
> `docs/oversampling_measurement.md`). `cargo test`: **114 passed / 0 failed / 4 ignored**;
> 19-case bench (oversample_2x 674.27 ns = 2.24x, 4x 1331.03 ns = 4.42x); clap-validator
> 33/0/0/11; bundle `2026-12-22T09:06:26Z` (7,830,016 B, SHA-256 `3227341ADDA8C5DC…`).
> Interactive FL Studio pass remains **UNVERIFIED** (owner). **Next: Phase 11 final release
> gate / owner manual checks — all five proposals are implemented.**

**How this list was derived:** repo evidence (pending task files, built artifacts,
recent prompt documents, missing infrastructure). It is `derived`, not an owner-authored
roadmap — the owner has not stated priorities in-repo beyond these signals. Update when
the owner confirms or changes direction.

## Evidence-based reading (2026-11-10)

1. **Preset UI — DONE (stale task).** `PROMPT_FOR_NEXT_AGENT.md` asks for a `preset_bar`
   function; `preset_bar` **already exists and is wired into the UI loop**
   (`src/gui/mod.rs`). The prompt file can be archived. → See [[Preset System]].
2. **GUI polish — largely landed.** `gui_redesign2.md`'s redesign instructions (custom
   knobs, integrated spectrum panel, dark framing) match the current `src/gui/` code.
   Remaining gaps vs. that document: ✗ no separate Bypass control (footer/rack has none —
   `mix` 0 % serves that role). Consider it superseded.
3. **Shipping pipeline — exercised.** `installer_output/Spectral Orgasm Setup.exe`,
   `target/bundled/` and a "Previous Working build" folder exist → release engineering
   has been used recently and matters.

## Candidate priorities (proposal — confirm with owner before treating as committed)

| # | Priority | Rationale (evidence) | Links |
|---|---|---|---|
| 1 | Fix/annotate stale root docs (README Slint sections, MEMORY) | actively misleads agents/humans; duplicated effort risk | [[Documentation Discrepancy Log]] |
| 2 | ✅ **DONE 2026-11-10** — clean `cargo test` + `cargo bench` baseline on record (15/15 tests; 7 bench cases) | results in [[Benchmarks]] | [[Testing Overview]], [[Benchmarks]] |
| 3 | Add CI running `cargo test` (Windows) on push/PR | only manual macOS CLAP workflow exists | [[Testing Overview]] |
| 4 | ✅ **DONE 2026-12-12** — editor-reopen claim refuted (A1), comb delay interpolated/glided (B1), analyzer drain fixed (A4) | small, concrete, verified-in-code observations | [[Known Bugs and Technical Debt]] |
| 5 | ✅ **DONE 2026-12-10** - RT-safety enforcement exists as `tests/rt_alloc.rs` (counting allocator, zero allocations; expanded in Phase 0 to 2 tests). Host wrapper remains uncovered - see [[Threading and Real-Time Safety]] | test-only coverage of `SpectralProcessor`; core constraint documented | [[Threading and Real-Time Safety]] |
| 6 | ✅ **DONE 2026-12-21** - Expose the 12 per-band envelope multipliers in the ENVELOPE SHAPING accordion (with global time/slow scale + curve controls); closes U-4 | previously automation-only, undiscoverable in UI | [[Parameter Architecture]], [[ADR-0014 Global Envelope Shaping]] |
| 7 | Clean repo hygiene: `mod.rs.bak`, empty `Spectral_Orgasm` file, legacy target DLLs | verified leftovers | [[Known Bugs and Technical Debt]] |
| 8 | ✅ **DONE 2026-11-10** — bench methodology fixed (`black_box` dB args) + comb/full-`process()` benches added and re-baselined | production-path cost now measurable: 463 ns/stereo sample ≈ 2 % of a core @ 44.1 kHz | [[Benchmarks]], tech-debt #13 |

## Explicitly NOT priorities (verified absences, no evidence of intent)

- Slint migration back — the move to egui is complete and deliberate
  ([[ADR-0002 egui Editor Replacing Slint]]).
- New plugin formats (LV2 metadata in `target/lv2-meta/` is a build artifact of the
  framework, not a shipped format decision).

## Related

[[Project Status]] · [[Development Workflow]] · [[Documentation Workflow]]
