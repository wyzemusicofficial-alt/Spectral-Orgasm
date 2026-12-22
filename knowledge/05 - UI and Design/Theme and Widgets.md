---
title: Theme and Widgets
role: ui
verification: verified
verified_on: 2026-12-22
sources: [src/gui/theme.rs, src/gui/widgets/]
---

# Theme and Widgets

The two visual layers of the editor, per `src/gui/theme.rs` and `src/gui/widgets/`
(verified 2026-11-10). Edit **here** first for any visual change — panels/cards elsewhere
consume these constants.

## Theme (`theme.rs`) — single source of truth

### Surfaces (exact values)

| Token | Hex | Used for |
|---|---|---|
| `BG_TOP` / `BG_BOTTOM` | `#05070C` / `#0A0E17` | whole-editor background (vertical gradient + `scanlines`) |
| `BG_PANEL` | `#0F131D` | rack, accordion bodies, preset bar/list |
| `BG_HEADER` | `#0D1018` | accordion header rows |
| `BG_INSET` | `#0A0E16` | readout pills, badges, dropdown field, graph canvas backing |
| `BG_INSET_HOT` | `#1A1E2A` | hover fill for inset controls (preset dropdown, menu rows) |
| `BG_INSET_PRESSED` | `#102232` | held (pointer-down) fill for inset controls |
| `BG_HEADER_HOT` | `#121621` | hover fill for accordion header rows |
| `BG_HEADER_PRESSED` | `#0E1E2D` | held (pointer-down) fill for accordion header rows |
| `BG_GRAPH` | `#06090F` | spectrum plotting area |
| `NEON_BORDER` | `#1E3A4D` | HUD surface / accordion edge, badges, toggles |
| `BORDER_DIVIDER` | `#161B29` | vertical rules between rack columns, menu divider |
| `SLIDER_TRACK` / `SLIDER_HANDLE` / `SLIDER_HANDLE_HOT` / `SLIDER_HANDLE_CORE` | `#1A1F2E` / `#D8DEE9` / `#E7ECF5` / `#8A909E` | rack and Web-mode slider tracks and handles |
| `TOGGLE_OFF` | `#141720` | toggle in its off state |

### Band identities (`BandTheme` struct: name/accent/card_bg/card_border)

| Band | Accent | Card bg | Card border |
|---|---|---|---|
| LOW | `#38BDF8` cyan | `#0C192A` | `#183C62` |
| MID | `#C084FC` purple | `#1C122E` | `#4C2A70` |
| HIGH | `#F87171` red | `#281216` | `#62222C` |

Accents: main `ACCENT = #38BDF8`, `ACCENT_WEB = #2DD4BF` (teal).
Text: `TEXT_PRIMARY #F1F5F9`, `TEXT_MUTED #94A3B8`, `TEXT_DIM #475569`.

### Typography

| Token | pt | Used for |
|---|---|---|
| `FONT_MICRO` | 8.5 | axis ticks, rack mode captions |
| `FONT_SMALL` | 9.0 | footer, version, band subtitles |
| `FONT_LABEL` | 9.5 | row labels, plot readouts, menu heading |
| `FONT_BODY` | 10.0 | buttons, value pills, column headings |
| `FONT_HEADING` | 11.0 | accordion titles |
| `FONT_BAND` | 14.0 | band names |
| `FONT_WORDMARK` | 21.0 | product wordmark |

`caps(text, size)` adds 0.5 pt tracking to all-caps headings (0.8 pt for band names);
egui has no tracking by default, which made 8–10 pt capitals read as a solid block.

### Metrics & helpers

- `HUD_RADIUS = 4` (panels, cards, buttons, badges, sliders, toggles; replaces the old
  `RADIUS = 8` and `RADIUS_SM = 5`), `MARGIN = 12` (panel padding), `ROOT_MARGIN = 14`
  (window edge), `GAP = 10`, `SECTION_GAP = 10`.
- `attached_bottom()` — a `BG_PANEL` `Frame` with **squared top corners, `HUD_RADIUS`
  bottom**, `NEON_BORDER` stroke, so accordion bodies visually merge with their headers.
- Neon tokens: `NEON_BORDER`, `HUD_GLOW_WASH/LIP/INSET`, `TITLE_GLOW_ALPHA/RADIUS`,
  `GLOW_WIDE/TIGHT_ALPHA`, `GLOW_SPREAD`, `BRACKET_LEN/WIDTH/INSET`,
  `SCANLINE_TINT/GAP`, `FOOTER_TICK_LEN`, `PLOT_GRID/PLOT_ZERO/FREQ_LABEL_BG`,
  `HANDLE_BLOOM_R/ALPHA`, plus the `KNOB_*` set (`KNOB_HOT_GAIN` for hover/drag,
  `KNOB_PRESSED_GAIN` for a held press).
- Neon helpers: `glow_stroke` (two halos + core), `vertical_gradient` (4-vertex mesh),
  `corner_brackets`, `scanlines`, `hud_surface_with_radius` / `hud_surface` (border +
  glow wash + accent lip + brackets; strokes use `StrokeKind::Inside` so the painter's
  own rect clip cannot halve the edge), `seam_blend` (hides the double stroke where an
  open accordion body meets its header), `glow_text` (wordmark bloom), `apply_visuals`
  (maps egui's stock styles for `TextEdit`, scroll bars and tooltips onto the palette;
  forces the dark theme; called once from `build()`). The scroll bar is **solid** rather
  than floating, so when a short host window makes it appear it reserves its gutter
  instead of covering the footer version / IMPORT edge.
- `paint_text()` - paints styled text at an exact position via pre-laid-out galley
  (workaround: `Painter::text` can't style) and **returns the painted `Rect`**, so callers
  can attach a chevron/underline to the real text width instead of guessing.
- `paint_text_truncated()` - same, but single-line with an ellipsis at a maximum width;
  used for user-supplied preset names in the dropdown and list.
- `state_color(rest, hot, held, hovered, down)` - the rest / hover / pointer-down colour
  for a painted control (each step one shade brighter); used by every pressed-state widget.
- `chevron()` - vector triangle disclosure arrows (egui default fonts lack `▸`/`▾`).

## Widgets (`widgets/`)

Split in remediation Phase 5 (2026-12-20) into `mod.rs` (shared metrics, parameter-write
and drag helpers, re-exports), `knob.rs`, `slider.rs` (sliders + column layout), `toggles.rs`
(toggles + accordion header + `segmented` selector), `badge.rs` (badge/value pill) and
`band_card.rs`.

Layout metrics (pub consts): `KNOB_SIZE 76`, `SLIDER_ROW_H 22`, `HEADER_H 30`,
`ROW_PITCH 26`, `HEADING_H 18`, `COLUMN_GAP 26`, `BAND_CARD_H 168`.

### Primitives (all draw into explicitly allocated `Rect`s)

Every painted control has an **instant pointer-down state** (one step darker/more
saturated than hover, no easing, no geometry or hit-area change): knob rim + arc glow,
value-pill border, slider fill/handle halo, mini toggle, `toggle_in` and accordion header.
`toggle_in`, `segmented` and `SliderConfig`/`slider` accept an `enabled` flag; a disabled
control paints with dim tokens and takes `Sense::hover()` so pointer clicks are ignored
(used by the Advanced row-2 clip controls while SAFETY CLIP is off, and by the row-3 Link
slider unless the stereo mode is Linked).

| Widget | Behaviour (verified) |
|---|---|
| `knob` | vertical drag to adjust; **frame-rate-independent** (anchored to drag-start, total pointer travel — so 60 Hz and 144 Hz feel identical); **Shift = ¼ sensitivity**; right-click **or** double-click resets to default; secondary button reserved for reset (right-drag doesn't move the value) |
| `slider` | `[label][track][badge]` row; click-track-to-jump + drag; double-click resets; badge right side; gain sliders show `-inf` at minimum; `SliderConfig.enabled` dims and ignores pointer; HUD radius + palette tokens |
| `value_pill` / `paint_badge` | recessed readout; pill is itself draggable+resettable like the knob |
| `toggle_in` | painted rectangular toggle used for WEB/Δ/Safety/DC/Soft Clip; `NEON_BORDER` when off; `enabled: false` dims and ignores clicks |
| `segmented` | painted integer selector (`IntParam`, one segment per label; used for INDEPENDENT / LINKED / MID/SIDE in Phase 9 and OFF / 2X / 4X in Phase 10): click a segment to select, pointer click focuses, Arrow keys step ±1 clamped, Home/End jump to the ends with an arrow focus-lock filter, focus outline + active/hot/pressed fill, `enabled: false` dims and ignores input; one `ParamSetter` gesture per change; unit test `segmented_selects_by_click_and_arrow_keys` |
| `accordion_header` | full-width disclosure row; returns its rect so the body can attach with matched corners; chevron state = open/closed; faint corner brackets only when closed |
| `band_card` | header (name, live range subtitle, rule) + one knob row — 3 knobs under band color |
| `slider_column` | heading + stacked `Row`s inside a column rect |
| `three_columns` | splits width into 3 equal rects + divider lines in the gutters |

### Parameter write helpers (verified)

- All writes go `ParamSetter::begin_set_parameter → set_parameter → end_set_parameter`
  (host sees one gesture — automation/undo friendly).
- `set_normalized` converts to param-normalized range; `reset_to_default` writes the
  param's default; `format_param_value` displays 2 decimals; `format_slider_value` uses
  `params::format_gain_db` for `gain_db` rows (`-inf` at the gain minimum).
- Drag math lives in `drag_norm()` (drag-start anchor + total travel + shift-fine).

### Row model

`Row { label, label_w, param, badge_w, gain_db }` - fixed label/badge widths keep columns aligned;
track absorbs the remainder. Used by the rack, Web columns and any slider list. `gain_db`
selects the `-inf` mute readout for Input/Output rows.

## Editing guidance (derived from the architecture)

- Colors/spacing → change in `theme.rs` only; never inline hex elsewhere.
- New control → add a widget primitive here taking `(ui, rect, id, …)` — don't hand-roll
  rects at call sites.
- Keep the fixed-rect discipline ([[UI Overview]] / [[ADR-0004 Explicit Rectangle GUI Layout]]).

## Related

[[UI Overview]] · [[GUI Architecture]] · [[Parameter Architecture]] ·
[[ADR-0004 Explicit Rectangle GUI Layout]]
