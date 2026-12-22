---
title: ADR-0014 Global Envelope Shaping
type: adr
status: accepted
date: 2026-12-21
supersedes: []
verification: verified
verified_on: 2026-12-22
sources: [src/params.rs, src/lib.rs, src/dsp/chain.rs, src/dsp/band.rs, src/dsp/transientshaper.rs, src/presets/format.rs, src/gui/mod.rs, src/gui/widgets/, tests/golden_dsp.rs, tests/rt_alloc.rs, benches/dsp_benchmarks.rs, docs/proposals/01-envelope-multipliers.md]
---

# ADR-0014: Global Envelope Shaping

## Context

The 12 per-band envelope multipliers (`{low|mid|high}_{fast|slow}_{attack|release}_mult`)
existed as host-only parameters with no GUI, and the envelope layer had no macro-level
scaling or shape control. Proposal 01 asked for three additive controls above the
multipliers: a global time scale, a slow-envelope scale and a follower curve. Defaults had
to leave every existing parameter ID, range, default and golden hash bit-identical, and the
`process()` path had to stay allocation-free and lock-free with no per-sample `powf`/exp.
Phase 8 also closes finding U-4 by exposing the 12 multipliers in the editor.

## Decision

- Add three host parameters to `SpectralOrgasmParams` (`src/params.rs`), total
  **51 → 54 (43 `FloatParam` + 11 `BoolParam`)**:
  - `env_time_scale` (`FloatParam`, 0.25–4.0, `Skewed(0.5)`, `" x"`, 4 dp, default `1.0`)
  - `env_slow_scale` (`FloatParam`, 0.5–4.0, `Skewed(0.5)`, `" x"`, 4 dp, default `1.0`)
  - `env_curve` (`FloatParam`, 0.0–1.0, `Linear`, 2 dp, default `0.0`)
  None of the three declares a smoother: `process()` reads `.value()` once per block and
  never steps a smoother for them (block-quantised changes are intentional).
- `ProcessingValues` gains `env_time_scale`, `env_slow_scale` and `env_curve`; `process()`
  snapshots them alongside `env_attack_ms`/`env_release_ms`.
- `env_times(base_attack_ms, base_release_ms, fam, frm, sam, srm, t_scale, s_scale)`
  (`src/dsp/chain.rs`) computes the four times with the global multipliers appended last:
  `[(a*fam)*t_scale, (r*frm)*t_scale, ((a*sam)*s_scale)*t_scale, ((r*srm)*s_scale)*t_scale]`.
  At `1.0 / 1.0` this is bit-identical to the old `base * mult` products.
  `ChannelProcessor::apply_block` takes the two scales and curve; each `BandState::apply_block`
  uses `env_times` and forwards `env_curve` to `TransientProcessor::set_curve`.
- `EnvelopeFollower` caches the `curve` and derives effective pole coefficients in
  `update_coeffs` / `set_curve` (once per block, never per sample): at `curve == 0.0` the
  effective coefficients are copied from the raw exponential coefficients bit-for-bit; for
  `curve > 0`, `coeff_eff = coeff + curve * ((1 - 1/N) - coeff)`, which blends the one-pole
  step `(1 - coeff) + curve * (1/N - (1 - coeff))` toward linear slew. `process()` is the
  original single expression `envelope = input_abs + coeff * (envelope - input_abs)` using
  the effective coefficient, with no per-sample branch or added arithmetic; the first
  implementation put the blend branch inside `process()` and regressed the full-chain
  benchmark by ~60 ns, so the blend moved to block-rate coefficient derivation. Curve is a
  character/shape control, not a timing control; it is clamped to `0..1` in `set_curve`
  (non-finite → `0.0`), and the envelope stays clamped to `0..10`. Non-finite input and
  silence handling are unchanged.
- GUI (`src/gui/mod.rs` + `src/gui/widgets/`): a new **ENVELOPE SHAPING** accordion between
  the utility rack and Web Mode Controls, closed by default (`envelope_open: false`). The
  body has one row of global `Time Scale`, `Slow Scale` and `Curve` sliders, then three band
  columns (`LOW BAND`/`MID BAND`/`HIGH BAND`) each with four multiplier rows: Fast Atk,
  Fast Rel, Slow Atk, Slow Rel. All 15 sliders reuse `slider_column`/`slider`; existing
  controls above the insertion point keep their positions and the ScrollArea absorbs the
  30 px closed header / open body overflow.
- Keyboard/focus (closes the Phase 8 "Done when"): custom `egui` `ui.interact` widgets do
  not take focus from pointer clicks by default, so `slider`, `toggle_in`, `mini_toggle`
  and `accordion_header` call `response.request_focus()` on pointer press/click as well as
  accepting Tab focus (`Sense::click*` carries `FOCUSABLE`) and paint a focus outline
  while focused. `slider` handles Arrow keys ±1 % normalized (Shift ±10 %) and Home/End,
  and installs `egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, .. }`
  via `set_focus_lock_filter` while focused so arrow keys adjust the slider instead of
  moving focus to a neighbour; toggles/headers activate on Space/Enter.
- Presets: `Preset::from_params` writes all three new IDs; `Preset::apply` still restores
  every declared default first (P1) then overlays present keys. `PRESET_VERSION` stays 1:
  old/partial v1 presets get `1.0 / 1.0 / 0.0` deterministically (the §6 version-bump
  premise predates the P1 reset). `tests/fixtures/clean-v1.json` stays untouched (41 keys).
- Extreme stacks (e.g. base 50 ms × slow 4 × slow scale 4 × time scale 4) are left
  uncapped beyond existing floor rules and documented as a usage risk.

## Consequences

- Defaults are bit-identical: the original 880 golden hashes are unchanged; three new
  golden configs (`env_time_scale_0p5`, `env_time_scale_2`, `env_curve_1`, each with a
  non-neutral attack so the envelope affects output) add 120 cases (total 1000) and are
  regenerated additively in a separate commit.
- Bit-exactness at `curve == 0.0` is tested against the original expression; a tiny
  non-zero curve leaves the exact branch and can drift by an ulp (documented, not a bug).
- Real-time path adds no allocation or locks; each follower caches steps beside coeffs
  (3 extra `f32` per follower, ~24 extra multiplies per block, no per-sample `exp`/`powf`).
- Tests cover `env_times` identity/scaling, follower ~63 % step response at curve 0/1,
  curve-0 bit equality, curve-1 divergence/bounds, forwarding, RT allocation sweeps
  including curve 0/1, preset key round-trip/legacy reset, widget click-to-focus and
  arrow-key focus retention among neighbours, and the `curve=1.0` bench case.
