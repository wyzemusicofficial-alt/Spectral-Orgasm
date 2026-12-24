---
title: UI Overview
role: ui
verification: verified
verified_on: 2026-12-22
sources: [src/gui/mod.rs, src/gui/widgets/, src/gui/settings.rs, src/gui/preset_bar.rs, src/gui/scale_menu.rs, src/lib.rs, src/bin/preview.rs]
---

# UI Overview

The editor's page structure and interaction model. **Stack: egui 0.36 via
`nice-plug-egui` 0.4** (no Slint — see [[Documentation Discrepancy Log]] row 1).
Deep-dives: [[Theme and Widgets]], [[Analyzer Interaction]], [[Preset System]],
and [[GUI Architecture]] for host integration.

## Window (verified)

- Initial logical size **1180 × 820** (`WINDOW_SIZE` in `src/lib.rs`, built from
  `gui::BASE_WIDTH/HEIGHT`), resizable with **50 % of that as the minimum**
  (`ResizeHint::resizable().with_min_logical_size(MIN_WINDOW_SIZE)`), tiled
  title "Spectral Orgasm".
- The page is always 1180 × 820 points inside a **vertical `ScrollArea`**. Window size changes
  the scale, not the layout. Open accordions scroll; at the default size the closed page
  already overflows slightly (tech-debt #15).
- Repaint throttled to 16 ms (≈60 Hz) while open; background is a `BG_TOP`→`BG_BOTTOM`
  vertical gradient plus faint procedural `scanlines`.

## GUI scale (verified 2026-12-22)

- **50 – 200 %** in fixed steps (`gui/settings.rs::UI_SCALE_STEPS`: 50, 75, 100, 125, 150,
  175, 200 %).
- Clicking the **title** opens the scale menu (the equivalent of Serum's logo menu): the
  steps plus **Set N% as default**. Dragging the **bottom-right grip** scales continuously.
- Both drive `egui::Context::set_zoom_factor`, **not** a window resize: `egui-baseview` then
  asks the host to resize the view by the same factor (VST3 `resizeView`, CLAP
  `host_gui.request_resize`).
- A host-driven edge drag also **scales** the page (`gui/resize.rs`): the zoom follows the
  window, and a window of another shape shows background around the centred page
  ([[ADR-0017 Window-Derived GUI Scale]]). Not yet checked in a DAW.
- The default lives in `<platform data dir>/ui.json` (`{"scale": 1.5}`) next to `presets/`.
  It is per installation, not per project, and seeds `EguiEditorState::from_size` when the
  plugin instance is created.
- The menu is hand-painted rather than stock buttons: `scale_menu_row` (in
  `gui/scale_menu.rs`) draws each 22 px row with `HUD_RADIUS`/`NEON_BORDER`, an accent
  selected state and a pointing-hand
  hover. "Already the default" allocates `Sense::hover()`, so it is visibly and
  functionally disabled. `apply_visuals` (called once in `build()`) maps egui's stock
  widget/scroll-bar/tooltip styles onto the palette and forces the dark theme.

## Section order (verified, `NiceEguiApp::ui`)

```
1.  header           — one 48 px row: "SPECTRAL ORGASM" wordmark (clickable → GUI-scale
                       menu, with ▾), subtitle "3-Band Transient Shaper • by J-HYE", and
                       the preset strip sharing the same row
2.  band_cards       - LOW | MID | HIGH cards, 3 knobs each (Attack / Sustain / Gain)
                       + live crossover-range subtitle ("20 - 200 Hz" etc.)
                       + compact S / B chips in the card header (solo / bypass)
3.  analyzer         — 330 px panel: live spectrum + LR4 curves + draggable crossover
                       handles + band readouts in header row
4.  rack (116 px)    — 3 columns: ENVELOPE (Attack/Release) | OUTPUT (In/Out/Mix)
                       | MODES (WEB toggle, Δ toggle + explanatory captions)
5.  accordion        - "ENVELOPE SHAPING" (cyan): row 1 global Time Scale / Slow Scale /
                       Curve sliders; row 2 3 columns LOW/MID/HIGH BAND with 4 multiplier
                       sliders each (Fast Atk/Fast Rel/Slow Atk/Slow Rel) - when envelope_open
6.  accordion        - "WEB MODE CONTROLS" (teal): 3 columns LOW/MID/HIGH comb
                       Delay/Feedback/Mix sliders - only when web_open
7.  accordion        - "ADVANCED" (cyan), 124 px body: row 1 SAFETY CLIP + DC BLOCKER toggles;
                       row 2 SOFT CLIP toggle + Threshold / Knee / Ceiling sliders (disabled and
                       dimmed while SAFETY CLIP is off); row 3 STEREO DETECTION segmented
                       selector (INDEPENDENT / LINKED / MID/SIDE) + Link slider (disabled and
                       dimmed unless mode is Linked); row 4 OVERSAMPLING segmented selector
                       (OFF / 2X / 4X) + "Latency: N samples" readout - when open
8.  footer           - neon hairline rule + accent tick, then "DRAG TO ADJUST •
                       DOUBLE-CLICK TO RESET • SHIFT FOR FINE TUNE • DRAG CORNER TO
                       SCALE" + "v0.1.0"
```

The corner grip (`ResizeState::grip`) is drawn **outside** the scroll area, pinned to the
window's bottom-right corner (20 pt, diagonal hatch, `ResizeNwSe` cursor, grab area at least
24 logical px). It is not a Tab stop; the title's scale menu is the single-click alternative.

## Layout philosophy (verified from module comments — important for edits)

Sections **allocate fixed rectangles** (`allocate_exact_size`, `ui.put(rect, …)`) and
paint into them; **nested auto-layout is deliberately avoided** because the previous
auto-layout implementation squeezed two band cards and the OUTPUT section off-screen.
When adding UI: compute rects explicitly, keep column math aligned via
`widgets::three_columns`, and re-check the scrollable total height.

The preset strip is not a separate section: `header` computes an explicit preset
rect on its own 48 px row and passes it to `PresetBarState::show` (state and drawing in
`src/gui/preset_bar.rs`). The old magic `cursor − (100 − 58)` offset is gone (tech-debt
#12 resolved).

Typography is tokenised (`FONT_MICRO` … `FONT_WORDMARK` in `theme.rs`) and headings use
`theme::caps()` for tracking. Opened accordions hide their double stroke via
`theme::seam_blend`, and every HUD surface strokes `StrokeKind::Inside` so its own
painter clip cannot halve the border.

## State machine bits (verified)

- Accordions: `envelope_open`, `web_open`, `advanced_open` booleans (all **closed by default**).
- `ScaleMenuState` (`gui/scale_menu.rs`): `open` — title/scale menu visibility;
  `default_scale` mirrors the value in `ui.json` so the menu can show "Already the
  default".
- `PresetBarState` (`gui/preset_bar.rs`): manager, cached preset list, dropdown open
  flag, selected filename, save-name text, editor window handle and pending import
  receiver; handle + pending import are cleared when the editor closes.
- `dragging_crossover: Option<Low|High>` — set on drag start near a handle, cleared on
  release; parameter gestures wrapped in `setter.begin/end_set_parameter`.
- `gui_ctx: Option<GuiContext>` — `Some` only while the editor is open; widgets no-op
  their parameter writes gracefully if it's gone (preset bar handles `None` manager too).
- Every knob/slider write goes through `ParamSetter` (host-visible for automation/undo).
- Slider rows jump to the pointer on a plain track click, follow a drag, and reset on
  double-click; Input/Output gain badges read `-inf` at the range minimum. Sliders are
  focusable by Tab or pointer click (with a focus outline); while focused, Arrow keys step
  1 % normalized (Shift 10 %), Home/End jump to the range ends, and an arrow-key focus
  lock filter keeps those keys from moving focus to a neighbour. Toggles and accordion
  headers take focus by Tab or click, activate with Space/Enter, and paint a focus
  outline ([[ADR-0014 Global Envelope Shaping]]). The stereo-mode `segmented` selector
  behaves the same way: pointer click selects a segment and focuses it, Arrow keys step
  ±1 clamped, Home/End jump to the ends and the arrow focus-lock filter keeps those keys
  on the selector; the Link slider is dimmed and pointer-disabled unless mode is Linked
  ([[ADR-0015 Stereo Detection Modes]]). The row-4 OVERSAMPLING selector reuses the same
  `segmented` widget (`OFF` / `2X` / `4X`, always enabled); the adjacent latency text is a
  read-only resolved value from `oversample` + the shared host sample rate (shows the
  capped factor's latency).

## Known UI constraints (verified)

- egui's default fonts lack `▸`/`▾` → chevrons are vector triangles (`theme::chevron`).
- No **global** bypass button in the UI (host bypass or Mix 0 % play that role). Each
  band card has a **B** chip for per-band bypass and an **S** chip for non-exclusive
  solo ([[ADR-0010 Per-Band Solo and Bypass Routing]]).
- The 12 per-band envelope multipliers and the 3 global envelope-shaping controls live in
  the **ENVELOPE SHAPING** accordion between the rack and Web Mode Controls (Phase 8). The
  accordion header adds 30 px when closed; existing controls above the insertion point keep
  their positions and the ScrollArea absorbs overflow below the 820 pt page height.
- The **ADVANCED** body is 124 px tall (64 px before Phase 7, 90 px before Phase 10): row 3
  (STEREO DETECTION selector + Link slider) sits 64 px below the body top and row 4
  (OVERSAMPLING selector + latency readout) sits 94 px below it; rows 1-3 keep their exact
  positions. At the default 1180×820 window the extra rows push them below the fold; the
  page ScrollArea scrolls to them without clipping. 150 % layout of rows 3-4 is
  **UNVERIFIED** (preview checks for Phase 9/10 not yet recorded; see `MANUAL_TESTS.md`).
- No dark/light toggle - theme constants only.
- Painted controls have an instant pointer-down state (no animation); disabled buttons
  (e.g. DELETE with no selection), the Advanced row-2 clip controls while SAFETY CLIP is
  off, and the row-3 Link slider while the stereo mode is not Linked are dimmed and ignore
  pointer hover/press/click (`enabled: bool` on `toggle_in`, `segmented` and
  `SliderConfig`, `Sense::hover()`). The row-4 OVERSAMPLING selector is always enabled.
- Long preset names are ellipsized inside the 170 px dropdown/list field, and the preset
  name `TextEdit` scrolls/clips within its own rect. At 200 % the **solid** scroll bar
  reserves a gutter, so the ScrollArea reaches the footer without covering the version
  text or the IMPORT edge.

## Development without a DAW

`cargo run --release --bin preview` opens the real editor (fake host, synthetic spectrum).
It does **not** process audio through the DSP chain — use it for layout/interaction work,
not sound tests.

## Related

[[Theme and Widgets]] · [[Analyzer Interaction]] · [[Preset System]] ·
[[Parameter Architecture]] (every control's parameter)
