# Remediation plan — acting on the `docs/overview/` review

**Owner of plan:** implementation agent. **Written:** 2026-12-20.
**Baseline:** branch `gui-neon`, HEAD `c851559` (after the preset-import crash fix).
**Input:** `OVERVIEW.md`, `quality-review.md`, `ui-review.md`, `architecture-candidates.md`
(Codex Astra 6.3, read-only review of `8b6e425` on 2026-12-19).

This file is the step-by-step checklist for closing **every** finding in those four reports,
including the ones already fixed after the review. Work top to bottom. Each phase is one
commit (or a small commit series) with its own verification gate.

---

## 0. How to use this plan

- Every phase has **Goal → Files → Steps → Done when → Docs → Commit**.
- Hard constraints from `AGENTS.md` apply to every phase: `process()` stays allocation-free
  and lock-free; no framework/dependency version bumps; GUI only through `rtrb` + atomics;
  finish with `cargo xtask bundle spectral_orgasm --release`; update the affected vault notes.
- **Golden hashes (`tests/golden_dsp.rs`) must not change** for phases 1–4 and 6–9 unless a
  proposal doc explicitly says a default changes output (none of proposals 01/03/04/05 do).
  Any diff in golden hashes means a refactor is not bit-exact — stop and fix.
- Baseline before starting anything:
  ```shell
  cargo fmt --all -- --check
  cargo clippy --all-targets -- -D warnings
  cargo test          # record passed/failed/ignored counts
  ```
  Expected: fmt + clippy clean, test suite green (77 passed / 3 ignored at the time of
  writing — confirm on your machine and write the number down).

---

## 1. Finding → status → phase map

| # | Source | Finding | Status at HEAD `c851559` | Phase |
|---|---|---|---|---|
| Q-H1 | quality-review | Web-off wipes ~0.44 MiB of comb buffers in the audio callback | **Fixed** `c04327a` + `ee2c1ef`, ADR-0012 (`valid_len` / `invalidate_history`) | — |
| Q-H2 | quality-review | `tests/dsp_correctness.rs` 2,142 lines, one flat file | **Open** | 3 |
| Q-H3 | quality-review | `prepare_block()` duplicates per-band × channel wiring; `lib.rs` repeats flat band fields | **Open** | 4 |
| Q-M1 | quality-review | `gui/mod.rs` (1,361 lines) and `gui/widgets.rs` (1,366 lines) oversized/state-heavy | **Open** | 5 |
| Q-M2 | quality-review | mono/stereo finalization rules duplicated in `chain.rs` | **Open** | 4 |
| Q-M3 | quality-review | `cargo fmt --check` fails; CI omits rustfmt | **Fixed** `8345f60`, `e14006c` | — |
| Q-M4 | quality-review | CI push filter excludes `gui-neon` | **Fixed** `e14006c` | — |
| Q-L1 | quality-review | `presets.rs` 895 lines — watch threshold, no split required yet | **Watch** (grows with proposals 01/03/05) | 6.0 |
| A-1 | architecture-candidates | O(1) comb history invalidation | **Fixed** (ADR-0012) | — |
| A-2 | architecture-candidates | Deep per-band `BandValues`/`BandState` module with `[Band; 3]` | **Open** | 4 |
| A-3 | architecture-candidates | Editor sections own their state (preset interaction, settings menu) | **Open** | 5 |
| U-1 | ui-review | Gain mute badge shows `-24.00` instead of `-inf` | **Fixed** `03af6b9` (`format_gain_db`, test in `widgets.rs`) | — |
| U-2 | ui-review | Slider click does not jump to pointer despite its doc | **Fixed** `03af6b9` (`clicked() \|\| dragged()`) | — |
| U-3 | ui-review | No pointer-down / pressed paint state on custom controls | **Open** | 6 |
| U-4 | ui-review | 12 per-band envelope multipliers are host-only (not in editor) | **Open by design** — expose with proposal 01 | 8 |
| U-5 | ui-review | `MANUAL_TESTS.md` "type `-inf`" wording conflated host vs editor | **Fixed** `d5b93f8` (recorded as host parameter field) | — |
| U-6 | ui-review | 60 Hz repaint cost unprofiled; runtime visual checks unverified | **Open** (runtime) | 6 |
| X-1 | OVERVIEW | Manual FL gate pending; import crash found and fixed | **Fixed** `d5b93f8`, `c851559`; VST3 + CLAP IMPORT retest PASS | 2 |
| X-2 | OVERVIEW | Installer not rebuilt for the verified bundle | **Open** | 2 / 10 |
| X-3 | OVERVIEW | Docs have contradictory age layers; `docs/overview/` untracked | **Partly fixed** (`55faeac`); folder still untracked | 1 |
| P-03 | roadmap | Proposal 03 soft clip / limiter | **Done** (2026-12-21) | 7 |
| P-01 | roadmap | Proposal 01 global envelope shaping (+ GUI for 12 multipliers) | **Done** (2026-12-21/22) | 8 |
| P-05 | roadmap | Proposal 05 stereo detection modes | **Done** (2026-12-22) | 9 |
| P-04 | roadmap | Proposal 04 oversampling + latency reporting | **Done** (2026-12-22) | 10 |

---

## Phase 1 — Bookkeeping and baseline (S)

**Goal:** get the review artifacts into git and freeze a clean baseline so every later phase
can prove it changed nothing unintended.

**Files:** `docs/overview/*` (currently untracked), `knowledge/04 - Development/Known Bugs and Technical Debt.md`,
`knowledge/00 - Dashboard/Project Status.md`.

**Steps**
1. Confirm working tree has no unrelated edits from the owner; do **not** stage the other
   untracked files (`Graphical Assets/`, `docs/prompts/`, `opencode.jsonc`, ...).
2. Commit `docs/overview/` as-is (including this plan). This is the review record.
3. Run the baseline commands from §0. Record test counts in the commit message.
4. Quick doc hygiene pass for X-3:
   - `Known Bugs and Technical Debt.md`: the old "Editor reopen likely panics" entry already
     says REFUTED in its body — make the heading/status marker match (no code change).
   - `Current Priorities.md`: keep the "large remaining refactors stay proposals" note but
     link this plan.
   - Leave stale historical docs (README, `Spectral_Orgasm_MEMORY.md`) alone — they are
     marked non-authoritative in AGENTS.md.

**Done when:** `git status` shows `docs/overview/` tracked; fmt/clippy/test green.

**Commit:** `docs(overview): commit review reports and remediation plan`

---

## Phase 2 — Remaining release-gate items (S)

**Goal:** close X-1/X-2 leftovers so the shipping artifact matches the verified source.

**Files:** `MANUAL_TESTS.md`, `installer.iss` (header comment only), `installer_output/`
(build output, not committed unless the repo tracks it — check `git ls-files installer_output`).

**Steps**
1. Manual FL Studio 26 checks still marked **UNVERIFIED** for the current bundle
   (`MANUAL_TESTS.md`, preset IMPORT crash-fix section):
   - cancel the file dialog (X / Esc) → button returns from `...`, nothing else changes;
   - import a valid preset `.json` → copied into the preset dir, list refreshes;
   - import a malformed `.json` → no crash, list unchanged;
   - repeat for VST3 and CLAP; record host/format/result rows.
2. Fix the stale `installer.iss` header comment (it still mentions legacy `*_clap.dll` /
   `*_vst3.dll`; `[Files]` already uses `spectral_orgasm.dll`).
3. Rebuild the bundle (`cargo xtask bundle spectral_orgasm --release`), verify
   `target/bundled/` timestamps are newer than the last source edit.
4. Compile `installer.iss` in Inno Setup, install, verify CLAP/VST3 load; record in
   `MANUAL_TESTS.md`. (If Inno Setup is unavailable in the agent environment, leave this as
   an owner checklist item and say so — do not claim it passed.)

**Done when:** `MANUAL_TESTS.md` has PASS/UNVERIFIED rows for every current-bundle check and
the installer item is either done or explicitly flagged for the owner.

**Commit:** `docs(release): record current-bundle manual checks; fix installer header`

---

## Phase 3 — Split `tests/dsp_correctness.rs` (finding Q-H2) (M)

**Goal:** break the 2,142-line integration test into topic files with local helpers so one
subsystem's tests can be read/run without scanning the whole sweep harness. No test is
deleted or renamed; assertions stay identical.

**Files:** `tests/dsp_correctness.rs` (deleted/emptied), new files under `tests/`, optional
`tests/common/mod.rs` only for helpers genuinely shared by ≥2 files.

**Current layout (line landmarks at baseline):**
- helpers `base_values`, `sine`, `render_mono`, `render_stereo`, `level_db`, ... (1–170)
- T3 invalid/overflow recovery (171–360)
- T5 Web history/toggles/fade (362–632)
- T1/T2/T9 crossover flatness, Mix/Delta, gain mute/ramp (636–1126)
- T3 gain/routing interplay (1127–1248)
- T4 block invariance & aligned automation (1249–1488)
- T7 automation characterization (1489–1712)
- full grid sweep generators + ignored `full_sweep` (1713–2142)

**Steps**
1. Inventory the test list before moving: `cargo test --test dsp_correctness -- --list` and
   save the output to compare afterwards.
2. Split by subsystem, one integration test binary per file:
   - `tests/dsp_recovery.rs` — T3 invalid/overflow/NaN recovery tests.
   - `tests/dsp_web_transitions.rs` — T5 history, toggles, fade tests.
   - `tests/dsp_crossover_sum.rs` — T1/T2 flatness, Mix/Delta, sweep generators and the
     `#[ignore]` `full_sweep` test.
   - `tests/dsp_gain_ramp.rs` — T9 mute/ramp/bit-identity tests.
   - `tests/dsp_block_invariance.rs` — T4 static and aligned-event invariance.
   - `tests/dsp_automation.rs` — T7 characterization tests.
3. Move only the helper functions each file needs next to that file. Keep `base_values` and
   render helpers in a small shared `tests/common/mod.rs` only if duplicated verbatim in two
   or more files; otherwise copy the few lines locally. Delete `_keep_helpers_used` if the
   split makes it unnecessary.
4. Each new file must stay well under 1,000 lines (aim ≤ 500).
5. Run:
   ```shell
   cargo test --test dsp_recovery --test dsp_web_transitions --test dsp_crossover_sum \
              --test dsp_gain_ramp --test dsp_block_invariance --test dsp_automation
   cargo test
   ```
   Compare `--list` output: same test names, same count, same ignored test (`full_sweep`).
   Golden hashes untouched.

**Done when:** `tests/dsp_correctness.rs` no longer exists; test count and names match
baseline; each file < 1k lines; clippy/fmt clean.

**Docs:** `knowledge/06 - Testing and Quality/Testing Overview.md` (file list), `Project Status.md`.

**Commit:** `test(dsp): split dsp_correctness into topic-focused integration tests`

---

## Phase 4 — Per-band module + shared finalization (findings Q-H3, A-2, Q-M2) (L)

**Goal:** one deep band abstraction owns per-band values and per-channel state; mono and
stereo share one finalization rule. Bit-exact: golden hashes must not change.

**Files:** `src/dsp/chain.rs`, new `src/dsp/band.rs` (or a private module inside `chain.rs`),
`src/dsp/mod.rs`, `src/lib.rs`, `tests/*` (the split files from Phase 3).

**Design (keep stack-resident, no dynamic dispatch, no allocation in `process()`):**
- Add a band index enum/constant: `pub const BANDS: usize = 3;` with indices `LOW`, `MID`,
  `HIGH` (or `enum Band { Low, Mid, High }` used only as a const index).
- `BandValues` (Copy): `attack`, `sustain`, `gain`, `fast_attack_mult`, `fast_release_mult`,
  `slow_attack_mult`, `slow_release_mult`, `comb: CombParams`.
- `ProcessingValues`: replace the 3 × (attack, sustain, gain) flat fields, the 12 mult
  fields, and `web_low/mid/high` with `pub bands: [BandValues; 3]`. Keep `input_gain`,
  `output_gain`, `mix`, `low_freq`, `high_freq`, `env_attack_ms`, `env_release_ms`, flags,
  `solo`/`bypass` at the top level. Update `src/dsp/chain.rs` tests (`base_values`, etc.) and
  any test helpers that construct `ProcessingValues`.
- `BandState` (per channel): `trans: TransientProcessor`, `comb: CombFilter`. `ChannelProcessor`
  holds `pub bands: [BandState; 3]` (plus crossover, gates, web fields).
  - `apply_block(&mut self, band_values: &[BandValues; 3], base_attack_ms, base_release_ms)`:
    loops `for b in 0..3`, computes the same products in the same order
    (`base_attack_ms * fast_attack_mult`, etc.), sets envelope times, and calls the three comb
    setters (delay → feedback → mix). **Watch f32 multiplication order** so results are
    bit-identical.
- `ChannelProcessor::process_with_input_gain` reads `vals.bands[i]` for shaping and gain.
- `SpectralProcessor::prepare_block` uses
  `for ch in [&mut self.left, &mut self.right] { ch.apply_block(&vals.bands, vals.env_attack_ms, vals.env_release_ms); }`
  and sets crossover/routing as today.
- `src/lib.rs::process()` builds `ProcessingValues { bands: [BandValues { ...params.low_*... }, ...], ... }`
  using a small private helper fn per band index or explicit array literal. Keep it on the
  audio thread and allocation-free (plain `Copy` struct literal).
- **Finalization (Q-M2):** add one private `#[inline] fn finalize_sample(wet: f32, dry: f32,
  vals: &ProcessingValues, output_gain: f32) -> f32` implementing exactly:
  delta/mix → `* output_gain` → `finite_or_zero` → optional `clamp(-1.0, 1.0)` → `clamp(-2.0, 2.0)`.
  `process_stereo_sample` calls it for L and R with the **one** shared `output_gain =
  self.output_gain_ramp.next()`; `process_mono_sample` calls it with its own ramp step.
  Do not move the ramp step inside the helper.

**Steps**
1. Land the band module first (Q-H3/A-2) with tests green + golden unchanged.
2. Land the finalization helper (Q-M2) as a separate small step, or same commit if the diff
   is small and clearly mechanical.
3. Run full `cargo test` (golden hashes identical), `cargo clippy --all-targets -- -D warnings`,
   `cargo fmt --all -- --check`.
4. Run `cargo bench --no-run` to confirm benches compile (they construct `ProcessingValues`).
5. Sanity-check RT: `cargo test --test rt_alloc`.

**Done when:** no `low_* / mid_* / high_*` parameter duplication in `chain.rs` prepare/process
code (only in `params.rs` IDs and preset serialization as required), golden unchanged, all
tests green, `chain.rs` under ~800 lines.

**Docs:** `knowledge/02 - Architecture/Audio Signal Flow.md`, `Threading and Real-Time Safety.md`
if structure description changes; `Documentation Discrepancy Log.md` if code contradicts a doc.

**Commit:** `refactor(dsp): pair per-band values/state and share sample finalization`

---

## Phase 5 — Editor section modules (findings Q-M1, A-3) (M)

**Goal:** take state out of the 1,361-line `gui/mod.rs` where a whole section can own it, so
changes to presets or the scale menu are local. Do **not** mechanically split every draw
helper.

**Files:** `src/gui/mod.rs`, new `src/gui/preset_bar.rs`, new `src/gui/scale_menu.rs`,
new `src/gui/widgets/` directory (step 5.2).

**Steps**
1. **Preset bar module (do first — biggest state cluster).**
   - Create `src/gui/preset_bar.rs` holding a `PresetBarState` struct with the fields currently
     on `SpectralOrgasmEditor`: `preset_manager: Option<SharedPresetManager>`,
     `preset_list`, `preset_dropdown_open`, `preset_selected`, `preset_save_name`,
     `window_handle`, `import_pending`.
   - Move `preset_bar()` (currently `src/gui/mod.rs:536-948`) and its helpers into the module
     as `PresetBarState::show(ui, rect)` (take `&mut self`; the manager lives inside it).
   - `SpectralOrgasmEditor::build` stores the `PlatformHandle` on `PresetBarState`;
     `editor_closed` clears it + pending import.
   - Construct `PresetBarState::new(Some(handle))` in `SpectralOrgasmEditor::new` (manager +
     initial list as today).
   - `header()` calls `editor.presets.show(ui, preset_rect)`.
   - Keep behaviour identical, including the background-thread import from commit `c851559`.
2. **Widgets directory (optional, only if time — mechanical but safe).**
   - Turn `src/gui/widgets.rs` into `src/gui/widgets/mod.rs` + `knob.rs`, `slider.rs`,
     `toggles.rs`, `badge.rs`, `band_card.rs`; re-export the public items from `mod.rs` so
     callers in `mod.rs` / `analyzer.rs` do not change. Move `#[cfg(test)]` tests beside the
     code they test; keep test names. Target each file < 500 lines.
3. **Scale menu (only if `mod.rs` is still > ~800 lines after 1–2).**
   - Move `gui_scale_menu`, `scale_menu_row`, the `gui_menu_open` / `ui_scale_default` state
     into `src/gui/scale_menu.rs` with a `ScaleMenuState` and one `show(ui, anchor, ...)` entry
     point. Leave `ui_scale_grip` in `mod.rs` unless it naturally belongs with it.

**Done when:** after step 1 `gui/mod.rs` ≲ 1,000 lines; preset state is owned by the preset
module; all existing tests pass; `cargo run --release --bin preview` renders identically
(spot-check preset save/load/delete/import + scale menu).

**Docs:** `knowledge/05 - UI and Design/UI Overview.md` (module list), `Preset System.md`
(location of `preset_bar`), `knowledge/02 - Architecture/GUI Architecture.md`.

**Commit:** `refactor(gui): give preset bar its own state module` (plus optional
`refactor(gui): split widgets into focused submodules`)

---

## Phase 6 — UI polish + runtime verification (findings U-3, U-4, U-6, Q-L1) (S–M)

**1. Pressed / pointer-down paint state (U-3).**
- In `src/gui/widgets.rs` add `let pressed = response.is_pointer_button_down_on();` next to
  the existing `hot`/`hovered` checks in `knob`, `value_pill`, `slider`, `mini_toggle`,
  `toggle_in` (and accordion header if it improves feel).
- Paint a restrained pressed colour: one step darker/more saturated than hover, instant
  change, no animation (review says no easing needed). Do not change geometry or hit areas.
- Verify in `cargo run --release --bin preview`: press-and-hold each control type.

**2. `presets.rs` threshold (Q-L1).**
- It is 895 lines at baseline. Proposal 03/01/05 will add parameter serialization lines to
  `Preset::from_params` / `Preset::apply`. Before that pushes it past ~1,000 lines, split
  format vs manager: `src/presets/mod.rs` (re-exports), `format.rs` (`Preset`, `ParamValue`,
  `from_params`, `apply`, `save_to_file`, `load_from_file`, `sanitize_filename`), `manager.rs`
  (`PresetManager`, `SharedPresetManager`, clean seeding). Keep tests with their type; keep
  the re-export path `crate::presets::{Preset, ...}` unchanged. Do this in the first proposal
  commit that touches `presets.rs`, not on its own.

**3. Runtime visual verification (U-6 and remaining ui-review rows).**
Run `cargo run --release --bin preview` (plus one FL Studio pass at the end) and record in
`MANUAL_TESTS.md`:
- gain In/Out at minimum shows `-inf` badge (U-1 runtime confirmation);
- slider track single click jumps to pointer; drag and double-click reset still work;
- 200 % zoom: no clipping, ScrollArea still reaches footer, preset bar hit areas intact;
- long preset name in the dropdown and name field does not overflow neighbouring controls;
- hover/pressed/disabled visuals read clearly at 100 % and 150 %;
- analyzer still updates on synthetic signal, no visible stutter (qualitative; note if CPU
  is a concern, profile before changing the 16 ms cadence).
- Keep the 12 envelope multipliers **host-only** for now and note it explicitly in UI docs;
  they become visible in Phase 8.

**Docs:** `Known Bugs and Technical Debt.md` (close U-3/U-6 notes), `MANUAL_TESTS.md`.

**Commit:** `fix(gui): add pressed paint states; record runtime UI checks`

---

## Phase 7 — Proposal 03: soft clip / limiter (P-03) (M)

**Goal:** implement `docs/proposals/03-soft-clip-limiter.md` under `safety_clip`.

**Files:** `src/params.rs`, `src/dsp/chain.rs` (+ `band.rs`), `src/lib.rs`, `src/presets*.rs`,
`src/gui/mod.rs` (Advanced section), `tests/*`, `docs/proposals/03-soft-clip-limiter.md`
(status line), new ADR.

**Steps**
1. Read the proposal end to end; note the count correction: 47 → 51 params (4 new float/bool
   fields: `clip_soft`, `clip_threshold`, `clip_knee`, `clip_ceiling`, plus add the 6 bool
   count note from `docs/proposals/README.md`).
2. Add the 4 parameters to `SpectralOrgasmParams` with the IDs/ranges/defaults from the doc
   (`clip_soft` bool default false; threshold/knee/ceiling dB default 0.0/0.0/0.0).
   Add them to `ProcessingValues` (snapshot in `lib.rs`) and `Preset::from_params` /
   `Preset::apply` (old v1 presets fill defaults → bit-identical sound). Update the
   params-count assertion and `params.rs` tests.
3. Implement the memoryless soft-knee curve in one private `#[inline]` function used by
   `finalize_sample`; when `safety_clip` is off or `clip_soft` is false, keep the current
   `clamp(-1.0, 1.0)` → `clamp(-2.0, 2.0)` path bit-exact. No allocation, no logs, no
   `powf` per sample beyond the doc's design.
4. GUI: add the 4 controls to the existing **Advanced** section (collapsible, already has
   Safety Clip); `clip_*` controls disabled/dimmed while `safety_clip` is off. Keep existing
   control positions fixed.
5. Tests: the proposal's transfer-function table (below/at/above threshold, knee = 0 equals
   hard clamp, ceiling, negative peaks, NaN already sanitized), old v1 preset loads with
   defaults, golden hashes unchanged when defaults/off, new golden config for soft clip if
   the doc asks for one.
6. `cargo test`, clippy, fmt, `cargo xtask bundle`; manual preview + FL check of Advanced UI.
7. ADR: `knowledge/08 - Decisions/ADR-0013 Soft Clip Limiter Stage.md`; update
   `Parameter Architecture.md`, `Audio Signal Flow.md`, `Feature Inventory.md`,
   `Preset System.md` (key count), `Project Status.md`, `Current Priorities.md`.

**Done when:** proposal checklist green, all defaults no-op, suite green.

**Commit:** `feat(dsp): add opt-in soft-knee safety clip behind safety_clip`

---

## Phase 8 — Proposal 01 + expose the 12 multipliers (P-01, U-4) (L)

**Goal:** implement `docs/proposals/01-envelope-multipliers.md` and give the 12 existing
per-band multipliers — plus the new global controls — a visible home in the editor.

**Files:** `src/params.rs`, `src/dsp/chain.rs`/`band.rs`, `src/dsp/transientshaper.rs`,
`src/lib.rs`, `src/presets*.rs`, `src/gui/mod.rs` (Advanced or a new Envelope disclosure),
`tests/*`, ADR.

**Steps**
1. Add the 3 additive params from the proposal (count 51 → 54 after proposal 03; confirm in
   doc): `env_time_scale`, `env_slow_scale`, `env_curve`, defaults 1.0 / 1.0 / 0.0 that are
   inert (bit-exact baseline).
2. Apply them where the proposal specifies: `prepare_block`/`BandState::apply_block` computes
   `env_attack_ms * time_scale`, `env_release_ms * time_scale`, slow multipliers ×
   `env_slow_scale` (clamped as doc says), and the follower curve law in
   `transientshaper.rs`. All still computed once per block, no allocation.
3. GUI: add an **Envelope** disclosure (or the Advanced sub-area the proposal recommends)
   containing the 3 new controls **and** the 12 existing per-band multipliers (low/mid/high
   fast/slow attack/release × base `attack_time`/`release_time`), grouped by band, compact
   layout that fits the 1180×820 budget without changing the default window height where
   possible (otherwise ScrollArea handles overflow). Add a value/format check that controls
   show sensible ms values. This closes U-4.
4. Preset v1 compatibility: absent keys → defaults (old presets sound identical); new keys
   serialized/restored by `Preset::from_params` / `apply`. Do the `presets.rs` split from
   Phase 6.2 in this commit if the file crossed ~1k lines.
5. Tests per proposal: defaults bit-exact (golden unchanged), scale behavior, curve law,
   preset round-trip, param count, any bench additions.
6. Docs + ADR (`ADR-0014 Global Envelope Shaping.md`), `Parameter Architecture.md`,
   `UI Overview.md`, `Current Priorities.md`, `Project Status.md`, `Testing Overview.md`.

**Done when:** defaults produce identical golden hashes; new GUI controls reachable by mouse
and keyboard focus; tests/clippy/fmt green; preview screenshot check.

**Commit:** `feat(dsp): add global envelope shaping and expose envelope controls`

---

## Phase 9 — Proposal 05: stereo detection modes (P-05) (M–L)

**Goal:** implement `docs/proposals/05-stereo-mid-side.md` — independent (default), linked,
mid/side modes + link amount.

**Files:** `src/params.rs` (3 additive IDs), `src/dsp/chain.rs` / band module,
`src/dsp/transientshaper.rs` (if a shared detector path is added), `src/lib.rs`, presets,
`src/gui/mod.rs` (rack or a new Stereo disclosure), `tests/*`, ADR.

**Steps**
1. Add the proposal's parameters with defaults = current independent behavior; update
   snapshot + preset serialization; update param-count tests.
2. Restructure stereo processing so detection gains can be computed across channels per the
   proposal, while the default path stays bit-exact (golden unchanged). Keep mono path
   defined (proposal says left channel / mode behavior — follow it).
3. GUI: mode selector + link control; keep existing positions; use custom toggle/segmented
   control consistent with the theme.
4. Tests: default identical; linked mode equal-gain on L/R; mid-side behavior; mono; preset
   round-trip; RT allocation test covers the new path.
5. Docs + ADR, parameter/flow/ui notes, status.

**Commit:** `feat(dsp): add stereo detection modes`

---

## Phase 10 — Proposal 04: oversampling + latency reporting (P-04) (L)

**Status:** **done 2026-12-22** — see `docs/proposals/04-oversampling.md` §9,
`docs/oversampling_measurement.md` and [[ADR-0016 Oversampling and Latency Reporting]].
One additive param (`oversample` IntParam, 57 total), internal ceiling deviation and a
third documented vendored CLAP latency patch are recorded there. Phase 11 remains.

**Goal:** implement `docs/proposals/04-oversampling.md` last (largest: resampler state,
2×/4× modes, host latency reporting).

**Files:** `src/params.rs` (`oversample`), new `src/dsp/oversample.rs` (or equivalent),
`src/dsp/chain.rs`, `src/lib.rs` (latency), vendor/nice-plug APIs for latency reporting as
verified in the proposal, presets, GUI, tests, ADR.

**Steps**
1. Read the proposal's resampler/latency design; verify the nice-plug / CLAP / VST3 latency
   APIs in `vendor/nice-plug-0.3.0` and the registry source before coding (AGENTS rule: verify
   nice-plug APIs in the crate, do not assume nih-plug names).
2. Add the parameter (default off → bit-exact) + preset/snapshot plumbing.
3. Implement per-channel oversampling state allocated in `new()`/`activate()`, zero allocation
   in `process()`; report latency via the host latency API and update on mode change.
4. Tests: off = golden identical; on = finite/bounded, anti-alias behavior sanity, RT alloc,
   latency value; bench compile.
5. GUI control in Advanced; docs + ADR; flag any CPU estimates as estimates.

**Commit:** `feat(dsp): add optional 2x/4x oversampling with latency reporting`

---

## Phase 11 — Final release gate

1. Ensure every phase passed: `cargo fmt --all -- --check`,
   `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo bench --no-run`.
2. `cargo xtask bundle spectral_orgasm --release`; confirm `target/bundled/` updated.
3. Full manual pass in FL Studio 26 (VST3 + CLAP) for every `MANUAL_TESTS.md` section that
   the changes touched, plus new controls from proposals 03/01/05/04; record host/format/
   rate/buffer/results; mark anything not run **UNVERIFIED**.
4. Rebuild the installer; verify installed paths / plugin loads.
5. Sync `Project Status.md`, `Known Bugs and Technical Debt.md`, `Current Priorities.md`,
   `Testing Overview.md`, and leave a session handoff in
   `knowledge/09 - AI Agent/Session Handoffs/`.

---

## Global definition of done for Codex's feedback

- [ ] All findings in §1 map to a phase and are checked off.
- [ ] `docs/overview/` and this plan are tracked in git (Phase 1).
- [ ] Every refactor phase (3–5) leaves golden hashes and test names unchanged.
- [ ] UI review items U-1…U-6 all have either a code change or a recorded manual verification.
- [ ] Proposals 03 → 01 → 05 → 04 implemented in that order, each with ADR + docs + tests,
      defaults bit-exact.
- [ ] Current bundle manually verified in FL Studio 26 for VST3 and CLAP, bundle rebuilt,
      installer rebuilt.
