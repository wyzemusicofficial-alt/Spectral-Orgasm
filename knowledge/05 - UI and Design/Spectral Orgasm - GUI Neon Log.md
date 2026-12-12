---
title: Spectral Orgasm - GUI Neon Log
role: ui
verification: verified
verified_on: 2026-12-12
sources: [src/gui/, Cargo.lock]
---

# Spectral Orgasm — GUI Neon Log

Append-only dated record of the neon-HUD restyle on branch `gui-neon`.
New entries go at the bottom; never rewrite earlier entries.

## 2026-12-12 — Phase 0: orient and rollback

- Base commit for the restyle: `eaab4fc` (tip of `hardening`). `gui-neon` forks from it;
  crash/DSP work stays on `hardening`.
- The prior analog GUI work was uncommitted. It is preserved on `backup/analog-wip`
  (commit `5360f2b`), including the SVG assets and `src/gui/assets.rs`. No branches
  deleted or reset. **Verified** with `git show --stat backup/analog-wip`.
- `Graphical Assets/` and `opencode.jsonc` remain untracked by design.

## 2026-12-12 — Concave spectrum fill finding

- **Hypothesis (until confirmed on screen with audio):** `Shape::Path` with
  `closed: true` and a non-transparent `fill` is tessellated as a triangle fan.
  `epaint-0.36.1/src/tessellator.rs`, `fill_closed_path`: the feathering branch emits
  `add_triangle(idx_inner + 2*(i-1), idx_inner, idx_inner + 2*i)` for `i in 2..n`, and
  the no-feather branch emits `add_triangle(idx, idx + i - 1, idx + i)` — both fan from
  vertex 0. A concave skyline therefore fans out from the first point instead of
  following the outline.
- Fix: `draw_spectrum` now builds a `Mesh` of convex quad strips, one strip per adjacent
  pair of points, anchored to `plot.bottom()`. Outline stroke is unchanged.
  Committed as `5087872 fix(gui): fill spectrum with convex quad strips`.
- **Verified:** `cargo check --all-targets` passes. Visual confirmation with live audio
  still pending (HYPOTHESIS until then).

## 2026-12-12 — Baseline and Phase 1

- `9a5ed0f gui: neon baseline (outer margin, subtitle)` — root `Frame` with
  `ROOT_MARGIN = 14` around the scroll area; subtitle now exactly
  `3-Band Transient Shaper • by J-HYE`. Plugin metadata, `ProjectDirs` and paths untouched.
- `2a2e312 feat(gui): neon theme tokens and drawing helpers`:
  - Tokens: `BG_TOP`/`BG_BOTTOM` gradient endpoints, `NEON_BORDER`, glow alphas
    (`GLOW_WIDE_ALPHA`, `GLOW_TIGHT_ALPHA`, `GLOW_SPREAD`), bracket metrics,
    sub-4 % `SCANLINE_TINT`.
  - Helpers: `glow_stroke` (2 halos + core), `vertical_gradient` (4-vertex mesh),
    `corner_brackets`, `scanlines`. Unused-yet helpers are `allow(dead_code)` and are
    wired in Phases 2–3.
  - App background now uses the vertical gradient mesh.
- Fonts: `assets/fonts/` does not exist yet, so `ctx.set_fonts` is intentionally not
  called; the default egui font stays in use. **Verified** by directory check.
- **Verified:** `cargo clippy --all-targets -- -D warnings` clean; `cargo test`
  29 + 1 + 2 + 1 passing, 0 failed.
