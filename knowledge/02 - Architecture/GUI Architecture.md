---
title: GUI Architecture
role: architecture
verification: verified
verified_on: 2026-12-22
sources: [src/lib.rs, src/gui/mod.rs, src/gui/theme.rs, src/gui/widgets/, src/gui/analyzer.rs, src/gui/preset_bar.rs, src/gui/scale_menu.rs, src/bin/preview.rs]
---

# GUI Architecture

How the editor is built and hosted. **Stack: `egui` 0.36 via `nice-plug-egui` 0.4 on a
`baseview` window** — there is no Slint in this repository (older docs claiming so are
stale; see [[Documentation Discrepancy Log]]).

## Host integration (verified from `src/lib.rs`)

- `type Editor = EguiEditor<gui::SpectralOrgasmEditor>` — the editor type is provided by
  `nice-plug-egui`.
- `SpectralOrgasm::default()` builds `EguiEditorState::from_size(1180×820, 1.0)` and a
  fully-initialized `SpectralOrgasmEditor`, stored in `initial_editor: Option<…>`.
- `editor()` calls `create_egui_editor(editor_state, repaint_notifier, settings, …)` with
  `EguiNiceSettings::new().with_tile("Spectral Orgasm").with_resize_hint(resizable, min = 1180×820)`.
  The editor struct is `take()`n — it exists **once**, moved into the window on first open.
- `RepaintNotifier` + `EguiEditorState` are the bridges nice-plug-egui uses between the
  host's editor open/close events and the egui repaint loop.

## The four-layer structure (verified from `src/gui/mod.rs` header comment)

| Layer | File | Role |
|---|---|---|
| Theme | `gui/theme.rs` | palette, band identities, spacing constants, panel frames, text/chevron helpers — **single source of truth for visuals** |
| Widgets | `gui/widgets/` | reusable primitives (split by kind): `knob.rs`, `slider.rs` (sliders + column layout), `toggles.rs` (toggles + accordion header), `badge.rs` (badge/value pill), `band_card.rs`; shared helpers re-exported from `mod.rs` |
| Analyzer | `gui/analyzer.rs` | spectrum plot + LR curve overlay + draggable crossover handles |
| Page | `gui/mod.rs` | `SpectralOrgasmEditor` + section order and page-level layout |

Two state-owning section modules sit beside the page module (remediation Phase 5):
`gui/preset_bar.rs` owns `PresetBarState` (preset manager, cached list, dropdown,
selection, save name, window handle, pending import) and draws the strip;
`gui/scale_menu.rs` owns `ScaleMenuState` (open flag + persisted default scale) and draws
the GUI-scale menu. `header()` in `mod.rs` calls into both. `gui/resize.rs` owns
`ResizeState`: window/zoom synchronisation and the corner grip
([[ADR-0017 Window-Derived GUI Scale]]).

**Design rule (documented in code, verified):** sections allocate *fixed rectangles* and
paint into them (`ui.allocate_exact_size`, `ui.put(rect, …)`, `painter.rect_filled`) —
deliberately **not** nested auto-layout, because a previous auto-layout implementation
squeezed band cards and the output section off-screen. This rule is preserved in
[[ADR-0004 Explicit Rectangle GUI Layout]].

## Editor state (`SpectralOrgasmEditor` fields, verified)

`params: Arc<SpectralOrgasmParams>`, `analyzer: SpectrumAnalyzer` (owns the rtrb consumer),
`sample_rate: Arc<AtomicF32>`, `gui_ctx: Option<GuiContext>` (captured in `build()`,
cleared in `editor_closed()`), `presets: PresetBarState` (manager, cached list, dropdown
open flag, selected filename, save name, editor window handle, pending import receiver;
the handle is set in `build()` and handle + receiver are cleared by `on_editor_closed()`),
`scale_menu: ScaleMenuState` (open flag + persisted default scale), disclosure state
(`web_open`, `advanced_open`), and `dragging_crossover: Option<CrossoverHandle>`.

## Frame lifecycle (`NiceEguiApp` impl)

```
build(egui_ctx, gui_ctx, frame)  → store GuiContext (param writes become possible), reset resize state
editor_closed()                  → drop GuiContext (never called by nice-plug-egui 0.4, tech-debt #16)
ui(ui, frame) per repaint:
   1. analyzer.process_fft()          — drain ring buffer, recompute dB spectrum (GUI thread)
   2. resize.begin_pass() (window size → zoom), paint background over the whole window
   3. request_repaint_after(16 ms)    — ~60 Hz refresh
   4. fixed 1180×820 page, centred: ScrollArea::vertical {
        header            — title, subtitle, rule; calls presets.show(...) (preset strip)
                            and scale_menu.show(...) when its menu is open
        band_cards        — LOW | MID | HIGH knobs (needs ParamSetter)
        analyzer::show    — spectrum + curves + crossover drag
        rack              — ENVELOPE | OUTPUT | MODES (WEB, Δ)
        accordion "ENVELOPE SHAPING"    → env_body (3 global controls + 12 multipliers)
        accordion "WEB MODE CONTROLS"   → web_body (3 comb columns)
        accordion "ADVANCED"            → advanced_body (row 1 Safety Clip/DC Blocker,
                                          row 2 Soft Clip + Threshold/Knee/Ceiling,
                                          row 3 stereo detection selector + Link slider,
                                          row 4 OVERSAMPLING OFF/2X/4X + latency readout)
        footer            — interaction hints + version
      }
   5. resize.grip()                   — corner grip, outside the page
```

Parameter edits always go through `gui_ctx.param_setter()` (`ParamSetter`), cloned once per
frame so widgets can borrow individual `FloatParam`s freely.

## Widget interaction conventions (verified in `widgets/`)

- Knobs: vertical drag adjusts; dragging is **frame-rate independent** (anchored at drag
  start, uses total pointer travel, not per-frame `drag_delta()`); **Shift = quarter
  sensitivity**; right-click or double-click resets to default.
- Sliders: click track to jump, drag to follow, double-click resets; Arrow/Shift+Arrow/
  Home/End nudge when focused; disabled sliders ignore the pointer.
- Toggles/accordion headers: click or Space/Enter; pointer click takes keyboard focus.
- `segmented` (Phase 9, `toggles.rs`): painted `IntParam` selector (INDEPENDENT / LINKED /
  MID/SIDE for row 3, OFF / 2X / 4X for row 4 oversampling) - click a segment, Arrow keys
  step ±1 clamped, Home/End jump, focus outline. Latency text beside row 4 is painted from
  `dsp::oversample::latency_for_param(value, host_sample_rate)` (shared atomic sample rate).
- Value pills below knobs are themselves draggable/resettable.
- Crossover handles in the analyzer: drag starts within 36 px of a handle line;
  low is clamped to `[20, high−100]`, high to `[low+100, 16000]`; cursor switches to
  `ResizeHorizontal` on proximity.
- Accordion chevrons are drawn as **vector triangles** because `▸`/`▾` glyphs are missing
  from egui's default fonts (code comment in `theme.rs`).

## Rendering & theming facts (verified)

- Dark palette in `theme.rs`: app bg `#080B11`, panels `#0F131D`, graph `#06090F`,
  border `#1C2233`; band accents LOW `#38BDF8` (cyan), MID `#C084FC` (purple),
  HIGH `#F87171` (red); main accent `#38BDF8`, WEB accent `#2DD4BF` (teal).
- The window is scrollable (`ScrollArea::vertical`) — content taller than the 820 px
  window scrolls rather than overflowing.
- Custom text painting via `theme::paint_text` (galley layout at exact positions) because
  `Painter::text` can't style text.
- Spectrum fill uses a closed `PathShape` (a `convex_polygon` renders concave shapes wrong
  — code comment in `analyzer.rs`).

## Standalone development harness

`src/bin/preview.rs` (`cargo run --release --bin preview`) instantiates the *real*
`SpectralOrgasmEditor` in an `EguiWindow` (1180×820) with:
- a fake `GuiContext` writing param changes straight into the param atomics, and
- a background thread feeding a deterministic synthetic signal (6 partials + LCG noise)
  into the ring buffer at ~44.1 kHz real-time rate, so the analyzer renders live.
This is the fastest way to iterate on UI without a DAW. Note: it does **not** run the
audio DSP chain — the spectrum shows the *input* test signal, not processed output.

## Related

[[Theme and Widgets]] · [[Analyzer Interaction]] · [[Preset System]] ·
[[ADR-0002 egui Editor Replacing Slint]] · [[ADR-0004 Explicit Rectangle GUI Layout]]
