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

## 2026-12-12 — Phase 2: neon knobs

- Commit `e04450b feat(gui): neon glass knobs with tick ring and arc bloom`.
- `draw_knob_body` rewritten; interaction (`knob()`, drag/reset/hit rect) untouched.
- New theme tokens: knob face gradient, rim, track, tick colours, 25 ticks (5 majors),
  arc inset/width, three arc-halo alphas, indicator geometry, `KNOB_HOT_GAIN`.
- `KNOB_SIZE` 52 → 76; `KNOB_PILL_W` 64 → 72; `BAND_CARD_H` 146 → 168 so the taller
  knob + value pill still fit. **Phase 3 must reclaim ≈22 px of vertical space** (title
  area) or the page will scroll.
- Disc is a 48-segment radial-gradient `Mesh`; ticks via `line_segment`; value arc =
  track + 3 bloom layers + core; indicator uses `th::glow_stroke` (2 halos + core).
  Hover/drag lights the rim in the band colour and scales halo alphas by `KNOB_HOT_GAIN`.
- **Verified:** `cargo clippy --all-targets -- -D warnings` clean; `cargo test`
  29+1+2+1 pass; standalone preview screenshotted at 100 % — knobs, tick rings, arcs
  and pills render, no clipping. Hover state compared pixel-wise before/after.
- **Hypothesis:** 200 % GUI scale sharpness not yet re-checked.

## 2026-12-12 — Phase 3: HUD panels, scanline chassis, compact title row

- Commit `fa3134e feat(gui): HUD panels, scanline chassis and compact title row`.
- `src/gui/theme.rs`:
  - New `hud_surface(painter, rect, border, accent, bracket)` — 1 px neutral border +
    3 px inner glow wash (`HUD_GLOW_WASH`, inset `HUD_GLOW_INSET`) + 1 px accent lip
    (`HUD_GLOW_LIP`) + `corner_brackets`. `HUD_RADIUS = 4` (sharper than legacy `RADIUS`).
  - New `glow_text(...)` — wordmark bloom: four offset low-alpha copies
    (`TITLE_GLOW_ALPHA`, `TITLE_GLOW_RADIUS`) then the text.
  - Removed the Phase-1/2 `allow(dead_code)` markers from `NEON_BORDER`, `SCANLINE_TINT`,
    `corner_brackets`, `scanlines` — all now live.
- `src/gui/mod.rs`:
  - Background: `th::scanlines` over the vertical gradient (panels paint over it, so the
    texture only shows in the gutters).
  - `item_spacing.y` is now 0; vertical rhythm is explicit `add_space` calls, with a
    documented layout budget: at 100 % the content viewport ends at y = 806 and the
    footer bottom must stay at or above it (no scrollbar).
  - `header` 100 → **48 px**: left-aligned brand block (`glow_text` wordmark + chevron,
    subtitle at 9.5 px) and the **preset strip shares the same row**.
  - `preset_bar` now takes an explicit `rect` from `header` — the old magic
    `cursor − (100 − 58)` offset (tech-debt #12) is gone.
  - Utility `rack` uses `hud_surface` (accent `ACCENT × 0.4` brackets).
- `src/gui/widgets.rs`: `band_card` uses `hud_surface` (accent × 0.55 brackets); title
  text now `TEXT_PRIMARY`.
- **Verified:** `cargo clippy --all-targets -- -D warnings` clean; `cargo test`
  29 + 1 + 2 + 1 = **33 passing**; standalone preview screenshotted at 100 % —
  compact header + preset strip render, cards/rack show brackets and glow lip, the
  spectrum fill follows the skyline (no triangle-fan artifact), and **no scrollbar**
  appears, so the ≈22 px reclaim in the compact title row was sufficient.
- Still legacy (Phase 4 candidates): preset bar surface itself, spectrum panel frame,
  Web-mode/Advanced accordions, footer, GUI-scale menu and settings popups.

## 2026-12-12 — Phase 4: HUD pass over analyzer, footer, accordions, preset bar and menu

- Commit `fda3482 feat(gui): complete neon HUD pass over panels and popups`.
- `src/gui/theme.rs`:
  - `hud_surface_with_radius(...)` extracted from `hud_surface(...)`: surfaces that butt
    against another (an open accordion header) keep the border + wash + lip but take a
    per-corner radius. `hud_surface` is now the `HUD_RADIUS` + brackets wrapper.
  - New tokens: `BG_INSET_HOT` (`#1A1E2A`), `PLOT_GRID`, `PLOT_ZERO`, `FREQ_LABEL_BG`,
    `HANDLE_BLOOM_R/ALPHA`, `FOOTER_TICK_LEN`; `attached_bottom()` now uses
    `NEON_BORDER` + `HUD_RADIUS` so it joins the header above it.
- `src/gui/analyzer.rs`: panel uses `hud_surface` (`NEON_BORDER`, `ACCENT`,
  `ACCENT × 0.4` brackets); graph uses `HUD_RADIUS` + `NEON_BORDER`; grid colours moved
  into theme tokens; spectrum outline and LR4 curves use `glow_stroke`; handles gain a
  17 px band-colour bloom disc; frequency pills use `FREQ_LABEL_BG`.
- `src/gui/mod.rs`: footer gets a `NEON_BORDER` hairline plus a 96 px accent tick. The
  preset bar is a HUD surface; brackets are skipped there (36 px tall, controls start at
  an 8 px margin, so corner ticks would collide). Controls drop `RADIUS_SM`/`BORDER` for
  `HUD_RADIUS`/`NEON_BORDER`, the dropdown hover uses `BG_INSET_HOT`, and disabled
  borders use `TEXT_DIM` so the disabled state is explicit, not just desaturated.
  The GUI-scale menu frame uses `NEON_BORDER` + `HUD_RADIUS`, an accent tick under the
  heading and an accent selected row.
- `src/gui/widgets.rs`: open accordion headers use `hud_surface_with_radius` with
  `HUD_RADIUS` + `NEON_BORDER`, matching `attached_bottom`.
- **Verified:** `cargo clippy --all-targets -- -D warnings` clean; `cargo test`
  29 + 1 + 2 + 1 = **33 passing**; standalone preview screenshotted at 100 % in the
  default state and with the scale menu open (the menu was forced open for the capture,
  then reverted). Header/preset strip, cards, analyzer, rack, accordions and footer all
  render without clipping and with **no scrollbar**.
- Vault notes refreshed against source: [[UI Overview]], [[Theme and Widgets]],
  [[Preset System]], [[Analyzer Interaction]], [[Project Status]] (scale clamp corrected
  to 50–200 %).

## 2026-12-12 — Phase 4 verification addendum

- **150 % GUI scale** checked in the standalone preview: all sections, footer and the
  corner grip fit, no scrollbar, and the vector-drawn chrome stays sharp (no baked
  assets to resample). `ui.json` was removed afterwards, restoring the 100 % default.
- The "settings popups" item in the Phase 4 candidate list has no separate surface: the
  only popups are the preset dropdown (now a HUD surface) and the GUI-scale menu.

## 2026-12-12 — Phase 5: typography scale, stock-widget palette, seams and edge polish

- `src/gui/theme.rs`:
  - Typography tokens `FONT_MICRO` 8.5 / `FONT_SMALL` 9 / `FONT_LABEL` 9.5 /
    `FONT_BODY` 10 / `FONT_HEADING` 11 / `FONT_BAND` 14 / `FONT_WORDMARK` 21. Every
    literal `RichText::size(…)` in `gui/` now points at one of these.
  - `caps(text, size)` — all-caps text with 0.5 pt tracking; used for headings,
    accordion titles and the scale-menu heading. Band names use 0.8 pt.
  - `apply_visuals(ctx)` — maps egui's stock styles (widget fills/strokes/radii,
    selection, text field, scroll bar, tooltips) onto the palette and forces
    `ThemePreference::Dark`. Called once from `build()`; both style variants are
    patched so a light system theme cannot flip the editor.
  - `seam_blend(painter, header, body)` — repaints a 3 px `BG_PANEL` band over the
    header/body join of an opened accordion, hiding the double stroke and accent lip.
  - `hud_surface_with_radius` strokes with `StrokeKind::Inside`; the previous `Middle`
    stroke was half-clipped by each surface's own `painter_at` rect, so every outer
    edge rendered at roughly half opacity.
  - Removed the now-unused `BORDER` and `RADIUS_SM` tokens (all call sites use
    `NEON_BORDER` / `HUD_RADIUS`).
- `src/gui/widgets.rs`: badges, sliders, toggles and accordion headers use
  `HUD_RADIUS` + `NEON_BORDER`/`Inside`; slider colours moved into
  `SLIDER_TRACK`/`SLIDER_HANDLE(_HOT/_CORE)`/`TOGGLE_OFF`; closed accordion headers gain
  faint corner brackets; open headers drop them (the body joins there).
- `src/gui/mod.rs`:
  - The GUI-scale menu no longer uses stock `Button`s: `scale_menu_row` paints a
    22 px HUD row (selected/hover/disabled states, pointing-hand cursor). The disabled
    "Already the default" row allocates with `Sense::hover()`, so it cannot be clicked.
    The `ui.separator()` is replaced by a `BORDER_DIVIDER` hairline.
  - Preset dropdown list: rows keep the rounded first/last corners and the accent
    border is painted **after** them (opaque rows used to cover it). A disabled preset
    manager dims the dropdown and SAVE label explicitly.
  - The preset name `TextEdit` takes `FONT_BODY`; the corner grip gets a HUD surface.
  - Footer hairline is drawn at `top + 0.5`, so a 1 px stroke is not half-clipped.
- **Verified:** `cargo clippy --all-targets -- -D warnings` clean; `cargo test`
  29 + 1 + 2 + 1 = **33 passing**; `cargo xtask bundle spectral_orgasm --release`
  refreshed both bundles. Standalone preview inspected at 100 % (default state) and
  150 % (all sections fit, no scrollbar, vector chrome sharp), plus forced states:
  WEB + ADVANCED open (seams invisible) and the preset dropdown + scale menu open
  (rounded list rows, selected/disabled menu rows). Forced flags reverted before
  committing; `ui.json` removed, so the default is 100 %.

