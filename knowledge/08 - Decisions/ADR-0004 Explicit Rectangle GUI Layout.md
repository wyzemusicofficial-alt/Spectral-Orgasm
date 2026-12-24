---
title: ADR-0004 Explicit Rectangle GUI Layout
type: adr
status: accepted
date: inferred
verification: verified
verified_on: 2026-11-10
sources: [src/gui/mod.rs, src/gui/widgets.rs]
---

# ADR-0004: Fixed-rectangle manual layout in egui (no nested auto-layout)

## Context

Verbatim rationale from the module header of `src/gui/mod.rs` (verified):

> "Sections allocate fixed rectangles and paint into them rather than relying on nested
> auto-layout. That is deliberate: the previous implementation fought egui's auto-layout
> (`set_width` inside frames inside horizontal rows) and ended up squeezing two of the
> three band cards and the whole OUTPUT section off-screen."

## Decision (verified in code)

- Every section calls `ui.allocate_exact_size(...)` (or `ui.put(rect, widget)`) with a
  **computed `Rect`**, then paints into it.
- Reusable widgets take the rect as an argument: `knob(ui, rect, …)`, `slider(ui, rect…)`,
  `toggle_in(ui, rect…)`, `band_card(ui, rect…)`, `slider_column(ui, col_rect…)`.
- Column geometry centralized in `widgets::three_columns()` (equal widths + gutter
  dividers); row pitch/heading/gap constants shared (`ROW_PITCH`, `HEADING_H`,
  `COLUMN_GAP`, `BAND_CARD_H`, `RACK_H`).
- One deliberate exception: the page-level `egui::ScrollArea::vertical` wrapping all
  sections (whole-page scrolling is auto-laid-out; sections inside are fixed).

## Consequences

- ✅ Long labels/values can't push cards or sections off-screen (the original bug class).
- ✅ Column alignment is deterministic; painter hit-rects match visuals exactly
  (analyzer interaction areas == painted geometry).
- ⚠️ Hard-coded pixel metrics (1180×820 window, 330 px analyzer, 116 px rack, magic
  header/preset-bar offsets) — responsive redesigns require manual arithmetic
  (tech-debt #12 documents the preset-bar coupling).
- ⚠️ New contributors must follow the convention; mixing auto-layout back in re-opens
  the old failure mode. Enforced socially via this ADR + module comments.

## Alternatives considered

- Nested `egui::Frame`/`horizontal`/`set_width` auto-layout — **tried and failed**
  (cards/output squeezed off-screen) per the code comment.
- egui `Grid`/`Table` for columns: not used; `three_columns` predetermines rects (the
  analyzer's drag geometry needs absolute rects anyway).

## Related

[[UI Overview]] · [[Theme and Widgets]] · [[GUI Architecture]] ·
[[Known Bugs and Technical Debt]] #12
