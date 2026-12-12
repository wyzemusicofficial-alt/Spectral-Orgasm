---
title: Theme and Widgets
role: ui
verification: verified
verified_on: 2026-11-10
sources: [src/gui/theme.rs, src/gui/widgets.rs]
---

# Theme and Widgets

The two visual layers of the editor, per `src/gui/theme.rs` and `src/gui/widgets.rs`
(verified 2026-11-10). Edit **here** first for any visual change — panels/cards elsewhere
consume these constants.

## Theme (`theme.rs`) — single source of truth

### Surfaces (exact values)

| Token | Hex | Used for |
|---|---|---|
| `BG_APP` | `#080B11` | whole-editor background |
| `BG_PANEL` | `#0F131D` | rack, accordion bodies, preset bar/list |
| `BG_HEADER` | `#0D1018` | accordion header rows |
| `BG_INSET` | `#0A0E16` | readout pills, badges, dropdown field, graph canvas backing |
| `BG_GRAPH` | `#06090F` | spectrum plotting area |
| `BORDER` | `#1C2233` | panel/card strokes |
| `BORDER_DIVIDER` | `#161B29` | vertical rules between rack columns |

### Band identities (`BandTheme` struct: name/accent/card_bg/card_border)

| Band | Accent | Card bg | Card border |
|---|---|---|---|
| LOW | `#38BDF8` cyan | `#0C192A` | `#183C62` |
| MID | `#C084FC` purple | `#1C122E` | `#4C2A70` |
| HIGH | `#F87171` red | `#281216` | `#62222C` |

Accents: main `ACCENT = #38BDF8`, `ACCENT_WEB = #2DD4BF` (teal).
Text: `TEXT_PRIMARY #F1F5F9`, `TEXT_MUTED #94A3B8`, `TEXT_DIM #475569`.

### Metrics & helpers

- `RADIUS = 8` (panels/cards), `RADIUS_SM = 5` (controls), `MARGIN = 12` (panel padding),
  `GAP = 10`, `SECTION_GAP = 10`.
- `attached_bottom()` — a `Frame` with **squared top corners, rounded bottom** so
  accordion bodies visually merge with their headers.
- `paint_text()` — paints styled text at an exact position via pre-laid-out galley
  (workaround: `Painter::text` can't style) and **returns the painted `Rect`**, so callers
  can attach a chevron/underline to the real text width instead of guessing.
- `chevron()` — vector triangle disclosure arrows (egui default fonts lack `▸`/`▾`).

## Widgets (`widgets.rs`)

Layout metrics (pub consts): `KNOB_SIZE 52`, `SLIDER_ROW_H 22`, `HEADER_H 30`,
`ROW_PITCH 26`, `HEADING_H 18`, `COLUMN_GAP 26`, `BAND_CARD_H 146`.

### Primitives (all draw into explicitly allocated `Rect`s)

| Widget | Behaviour (verified) |
|---|---|
| `knob` | vertical drag to adjust; **frame-rate-independent** (anchored to drag-start, total pointer travel — so 60 Hz and 144 Hz feel identical); **Shift = ¼ sensitivity**; right-click **or** double-click resets to default; secondary button reserved for reset (right-drag doesn't move the value) |
| `slider` | `[label][track][badge]` row; click-track-to-jump + drag; badge right side |
| `value_pill` / `paint_badge` | recessed readout; pill is itself draggable+resettable like the knob |
| `toggle_in` | painted rectangular toggle used for WEB/Δ/Safety/DC |
| `accordion_header` | full-width disclosure row; returns its rect so the body can attach with matched corners; chevron state = open/closed |
| `band_card` | header (name, live range subtitle, rule) + one knob row — 3 knobs under band color |
| `slider_column` | heading + stacked `Row`s inside a column rect |
| `three_columns` | splits width into 3 equal rects + divider lines in the gutters |

### Parameter write helpers (verified)

- All writes go `ParamSetter::begin_set_parameter → set_parameter → end_set_parameter`
  (host sees one gesture — automation/undo friendly).
- `set_normalized` converts to param-normalized range; `reset_to_default` writes the
  param's default; `format_param_value` displays 2 decimals.
- Drag math lives in `drag_norm()` (drag-start anchor + total travel + shift-fine).

### Row model

`Row { label, label_w, param, badge_w }` — fixed label/badge widths keep columns aligned;
track absorbs the remainder. Used by the rack, Web columns and any slider list.

## Editing guidance (derived from the architecture)

- Colors/spacing → change in `theme.rs` only; never inline hex elsewhere.
- New control → add a widget primitive here taking `(ui, rect, id, …)` — don't hand-roll
  rects at call sites.
- Keep the fixed-rect discipline ([[UI Overview]] / [[ADR-0004 Explicit Rectangle GUI Layout]]).

## Related

[[UI Overview]] · [[GUI Architecture]] · [[Parameter Architecture]] ·
[[ADR-0004 Explicit Rectangle GUI Layout]]
