---
title: Analyzer Interaction
role: ui
verification: verified
verified_on: 2026-12-12
sources: [src/gui/analyzer.rs]
---

# Analyzer Interaction

The spectrum/crossover panel and its drag interactions (`src/gui/analyzer.rs`,
verified 2026-11-10). Visual math for the FFT itself: [[Spectrum Analyzer]];
curve-formula caveat: [[Three-Band Crossover]].

## Panel geometry (verified constants)

- `PANEL_H = 330` (header row + graph), full available width.
- Graph canvas inset: +10 left/right, top at `panel.top + 30`, bottom −10.
- Reserved gutters inside the graph: **right 36 px** (dB labels), **bottom 16 px**
  (frequency labels); plot area further padded 8/6 px.
- Axes: `F_MIN 20` – `F_MAX 20 000` Hz **log10**; `DB_MIN −60` – `DB_MAX +6` linear.
- `HANDLE_HIT = 36` px — horizontal grab radius around a crossover line.

`Axis` helper: `x_of(freq)` / `freq_at(x)` do the log mapping; `y_of(db)` inverts the
dB range (clamped).

## What's drawn (in order, verified)

1. Panel frame + header: `BG_PANEL` + `hud_surface` (`NEON_BORDER`, `ACCENT` glow,
   `ACCENT × 0.4` brackets, `HUD_RADIUS`), then title "SPECTRUM & CROSSOVER" (left) and
   live band readouts (right, band-colored: `LOW 20 – x Hz`, `MID x – y Hz`,
   `HIGH y – 20000 Hz`).
2. Graph bg (`BG_GRAPH`), `HUD_RADIUS` corners + `NEON_BORDER` stroke.
3. Grid: dB lines at 6/0/−12/−24/−36/−48/−60 (0 dB highlighted), freq lines at
   50/100/200/500/1k/2k/5k/10k; labels 20/100/1k/10k bottom, dB right.
4. Spectrum: translucent quad-strip fill + `glow_stroke` outline (ACCENT @ 50 %,
   two halos + 1.2 px core).
5. Crossover curves: responses from the real `BiquadCoeffs` LR4 coefficients (160 steps),
   band colors, drawn with `th::glow_stroke` (two halos + 1.8 px core).
6. Guides: vertical lines at the two crossover x positions; band names (LOW/MID/HIGH)
   at `plot.top + 40`, placed at **geometric-mean** frequencies of each band
   (`√(f1·f2)` — log-scale centring).
7. Handles: concentric circles (r17 bloom → r12 glow → r8 BG_GRAPH → r8/2.5 stroke →
   r2 core) at the −6 dB crossing (`y_of(−6)`), frequency labels above
   (`draw_freq_label`: translucent rounded backing, `FREQ_LABEL_BG`). The two wide halo
   discs are clipped to the plot area (a handle at 20 Hz / 20 kHz sits on the plot edge);
   the ring and core are not clipped.

## Interaction (verified)

- One `ui.interact(graph_rect, id, click_and_drag)` owns all pointer input.
- **Cursor:** when hovered within `HANDLE_HIT` of either handle x (and below plot top) →
  `ResizeHorizontal`.
- **Drag start:** nearest handle within 36 px wins (`dist_low ≤ dist_high` picks LOW);
  calls `setter.begin_set_parameter` on that param.
- **Drag:** `freq_at(x)` → clamp:
  - LOW: `[20, high_freq − 100]` (min 30 floor),
  - HIGH: `[low_freq + 100, 16000]` (min→15 000 ceiling logic in code).
- **Release:** `end_set_parameter` — one clean gesture for host automation.
- `dragging: Option<CrossoverHandle>` lives on the **editor** (`gui/mod.rs`), passed in
  as `&mut` — state survives across frames, cleared on drag stop.

## Data inputs (`AnalyzerInput`)

`db_bins` (spectrum), `sample_rate` (shared `AtomicF32`), `setter`, both `FloatParam`s,
and current `low_freq`/`high_freq` values — assembled fresh each frame in `gui/mod.rs`.

## Known caveats (verified)

- The drag hit-test considers only x-distance (any y inside graph works) — dragging
  near a guide line far from the handle still grabs it; intentional per code.
- No keyboard control for crossovers here (params are still host-automatable/typed in
  the DAW).

## Related

[[Spectrum Analyzer]] · [[Three-Band Crossover]] · [[Parameter Architecture]] ·
[[UI Overview]]
