---
title: "Session Handoff 2026-12-15 14-07 - Per-band solo/bypass"
type: session-handoff
project: spectral_orgasm (nice-plug VST3/CLAP)
working_directory: "C:\\Users\\AnonGamer1\\Documents\\vst_plugin_making_session\\nice-plug_(project)\\spectral_orgasm"
date: 2026-12-15
time: 14-07
status: complete
verification: verified
---

# Session Handoff - Per-band solo/bypass (proposal 02)

## 1. Project & session context

- **Project / working directory:** `spectral_orgasm`, branch `gui-neon`.
- **Session objective:** continue post-hardening work; owner selected proposal 02
  (per-band solo/bypass) from `docs/proposals/`.
- **Relevant files & systems:** `src/params.rs`, `src/dsp/chain.rs`, `src/lib.rs`,
  `src/presets.rs`, `src/gui/widgets.rs`, `src/gui/mod.rs`, `tests/`, ADR-0010.

## 2. Completed work

- Six additive bool params (`low/mid/high_solo`, `low/mid/high_bypass`), defaults false;
  41 → 47 parameters (37 float + 10 bool).
- `ProcessingValues` carries `solo` / `bypass`; `ChannelProcessor` owns `band_gate`,
  `band_mix`, targets, `routing_step`, `routing_active`. 15 ms per-sample linear ramp,
  exact endpoint snapping, neutral path is the original `p_low + p_mid + p_high`.
- Solo decides audibility, bypass selects raw vs. shaped content, solo wins over bypass;
  envelopes/combs keep running while gated.
- GUI: `widgets::mini_toggle`, S/B chips in each band-card header (top-right).
- Presets: six IDs in `from_params` / `apply`; `PRESET_VERSION` unchanged. Fixture test
  now checks the old 41 keys and asserts the new six are absent.
- Tests: 5 chain tests (truth table, precedence, ramp, click bound, neutral path), preset
  flag round-trip, RT-allocation toggles masks every block, two new golden configs.
- Docs: ADR-0010 + index, proposal 02 implementation notes, proposal README counts,
  Parameter Architecture, Audio Signal Flow, UI Overview, Project Status, Preset System,
  Feature Inventory, Testing Overview, Benchmarks, Current Priorities, `PROGRESS.md`,
  `MANUAL_TESTS.md`, `LESSONS_NICE_PLUG.md`.
- Verification: `cargo test` **41 passed / 2 ignored**; `cargo clippy --all-targets
  -- -D warnings` clean; `git diff --numstat tests/golden/hashes.golden` → **80 added,
  0 removed** (all pre-existing hashes unchanged); `cargo bench --bench dsp_benchmarks`
  stereo **452.10 ns** / web **470.70 ns** / chain **168.94 ns** (within ±1 % of the
  2026-12-14 run); `cargo xtask bundle spectral_orgasm --release` **pass** (CLAP + VST3
  in `target/bundled/`, 2026-12-15 14:10); `preview.exe` launched and stayed alive;
  `clap-validator 0.4.1` **33 success / 0 failed / 0 warnings / 11 skipped**.

## 3. Current working state

- **Implementing now:** nothing; the feature and docs are complete and ready to commit.
- **Investigated but unfinished:** DAW hand tests in `MANUAL_TESTS.md` §6a (no DAW here).
- **Exact stopping point:** commit on `gui-neon` with
  `feat(ui): add per-band solo and bypass`, then hand over. The only standing backlog is
  the pre-existing one (proposals 01/03/04/05, envelope-multiplier UI, MEGAPROMPT paste,
  upstreaming the vendored nice-plug patches).

## 4. Technical discoveries

- Declared `FloatParam` smoothers are inert here (`.value()` only, no `next_step()`), so
  the routing fade had to live in `ChannelProcessor`. Same lesson as `LESSONS_NICE_PLUG.md`.
- `mix == 1.0` / `0.0` branches in `blend_band` are what make soloed/bypassed endpoints
  exact; the generic lerp alone is not bit-identical.
- clippy `too_many_arguments` fires at 8; `mini_toggle` and `band_card` use the same
  `#[allow]` precedent as `gui/analyzer.rs`.
- Existing `Clean.json` files are never overwritten, so old installs keep a 41-key Clean
  preset by design; loading it leaves the six new flags at their session values.

## 5. Decisions

- UI placement (the proposal's open question) resolved with 18×15 S/B chips in the card
  header; no existing control moved. Recorded in ADR-0010.
- Non-exclusive solo + "solo decides audibility, bypass selects content" kept exactly as
  the proposal's truth table.
- `PRESET_VERSION` stays 1; v1 presets load with all flags false.

## 6. Outstanding work

- Release gates for this change: bench, bundle, clap-validator, preview smoke test — all
  **passed** (see §2). Only the commit remains.
- DAW hand tests in `MANUAL_TESTS.md` §6a (solo/bypass) remain unrun (no DAW here).
- Standing backlog: [[Current Priorities]] (proposal 01/03/04/05, UI for multipliers),
  `MEGAPROMPT.md` paste, upstream the vendored nice-plug patches.

## 7. Immediate next steps (numbered, actionable)

1. Commit with `feat(ui): add per-band solo and bypass` plus the doc updates.
2. Owner: run `MANUAL_TESTS.md` §6a (S/B chips, preset restore, WEB interaction) in FL
   Studio when the machine is available.
3. If continuing development, pick the next proposal (01 envelope multipliers is next in
   number; the 12-multiplier GUI is the oldest usability gap).

## 8. Important files

| Path | Why it matters |
|---|---|
| `src/dsp/chain.rs` | routing state machine, ramp, blend, chain tests |
| `src/params.rs` | six new IDs; 47-param bookkeeping test |
| `src/gui/widgets.rs` | `mini_toggle` + `band_card` header chips |
| `src/presets.rs` | flag save/apply + v1 fixture compatibility |
| `tests/golden/hashes.golden` | 80 added lines, no modified hashes |
| `knowledge/08 - Decisions/ADR-0010 Per-Band Solo and Bypass Routing.md` | decision record |
| `docs/proposals/02-band-solo-bypass.md` §10 | what shipped vs. the proposal |

## Consistency check

- [x] Project Status / Parameter Architecture / Audio Signal Flow / UI Overview / Preset
      System / Feature Inventory / Testing Overview updated
- [x] Test results recorded in [[Testing Overview]]
- [x] Decision recorded in [[ADR Index]]; no new bugs found
