---
title: ADR-0017 Window-Derived GUI Scale
type: adr
status: accepted
date: 2026-12-22
supersedes: []          # amends ADR-0007 (grip math and host-resize behaviour)
verification: verified  # unit simulation + preview harness; DAW feel is unverified
verified_on: 2026-12-22
sources: [src/gui/resize.rs, src/gui/mod.rs]
---

# ADR-0017: Host window size drives the GUI scale; one module owns the sync

## Context

[[ADR-0007 GUI Scale via Zoom Factor]] left drag-to-resize rough, for four reasons found in
the dependency source:

1. The corner grip added up per-frame point deltas, but each zoom step changes what a point
   means, so the drag fed back into itself and tracked unevenly.
2. `egui` applies a new zoom one pass after it is requested, while `egui-baseview` has
   already resized the window.
3. A host edge drag reflowed the fixed-rect page (black areas, clipping) instead of scaling.
4. `nice-plug-egui` 0.4 declares `editor_closed()` but never calls it, so per-window state
   must be reset in `build()`.

## Decision

`src/gui/resize.rs` (`ResizeState`) owns window/scale synchronisation.

- The page is always laid out at `BASE_WIDTH` x `BASE_HEIGHT` points (`page_rect`).
- Host resize: zoom = `min(width / 1180, height / 820)`, clamped to 50-200 %. The window is
  left as the host set it; a different shape shows background around the centred page.
- Chosen zoom (grip, menu, keyboard, new window): the window takes the page's shape.
- The grip uses total travel since the press, projected on the page diagonal, in
  window units (points x zoom), in 0.25 % steps.
- The window size is read from `baseview`, not from `egui`'s screen rect.

## Consequences

- ✅ Edge drags scale the interface; the grip follows the pointer.
- ✅ A host that clamps the window (for example 200 % on a small screen) gets a smaller zoom
  that fits instead of a clipped page.
- ⚠️ Depends on `egui-baseview` 0.7 resizing the window on a zoom change. The tests model that
  with `FakeWindow`; re-check it on any framework bump.
- ⚠️ A VST3 host that refuses `resizeView` is still undetected (tech-debt #14).
- ℹ️ Tracking in a real DAW (FL Studio, VST3 and CLAP) is unverified.

## Alternatives considered

- `ResizeHint::preserve_aspect_ratio` - `adjust_size` derives width from height, so a
  horizontal-only host drag would do nothing.
- Scaling with layer transforms instead of zoom - blurrier text.
- Patching or vendoring `egui-baseview` - not needed.

## Related

[[ADR Index]] · [[ADR-0007 GUI Scale via Zoom Factor]] · [[UI Overview]] · [[GUI Architecture]]
