---
title: ADR-0007 GUI Scale via Zoom Factor
type: adr
status: accepted
date: 2026-11-12
supersedes: []
verification: verified
verified_on: 2026-11-12
sources: [src/gui/settings.rs, src/gui/mod.rs, src/lib.rs, src/bin/preview.rs, Cargo.toml]
---

# ADR-0007: GUI scaling through `egui` zoom factor, not window resize

> **Amended 2026-12-22 by [[ADR-0017 Window-Derived GUI Scale]]:** the grip math, the code
> locations below and the statement that a host resize only adds canvas are out of date.
> Scaling through the zoom factor still stands.

## Context

A plugin editor is not a window: `baseview` creates a **`WS_CHILD` HWND with no frame**
inside a host-owned window (`baseview-0.3.2/src/wrappers/win32/style.rs:11-15`). There is
therefore no non-client area, no `WM_NCHITTEST` border and no OS resize loop — "drag the
window border" is not available to any plugin in this stack.

Two mechanisms *are* available:

1. **Host-driven resize** — the host changes the child size; `nice-plug` reports it through
   `ResizeHint` (`nice-plug-core-0.3.0/src/editor.rs:249-255`).
2. **Plugin-driven resize** — the editor calls `egui::Context::set_zoom_factor`;
   `egui-baseview-0.7.0/src/window.rs:611-614` multiplies the logical size by the new zoom
   and asks the host to resize the view (VST3 `IPlugFrame::resizeView` at
   `nice-plug-0.3.0/src/wrapper/vst3/view.rs:272`, CLAP `host_gui.request_resize` at
   `nice-plug-0.3.0/src/wrapper/clap/wrapper.rs:2915`).

The layout is fixed-rectangle and scroll-based ([[ADR-0004 Explicit Rectangle GUI Layout]]),
so a larger window **reflows and adds canvas — it does not scale**. Users comparing this
plugin to Serum 2 expect the logo-menu percentages, a corner drag that shrinks/grows the
whole interface, and "set as default".

## Decision (verified in code)

- **Scale is `egui`'s zoom factor.** Both the title menu and the corner grip call
  `set_zoom_factor` (`src/gui/mod.rs:344`, `:416`). No custom transform matrix, no manual
  `ui.scale` of every metric.
- **Range 50 %–200 %**, steps `[0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0]`
  (`src/gui/settings.rs`). Values from disk or from a drag are clamped by
  `UiSettings::clamp_scale`, which maps non-finite input back to `1.0`.
- **The corner grip drives zoom, not the window size** (`src/gui/mod.rs:397-439`):
  `target = current × (1 + drag_delta.x / BASE_WIDTH)`, rounded to 1 %. `BASE_WIDTH` is the
  logical width at 100 %, so the ratio is the exact physical growth factor.
- **Minimum window size is the base layout at the lowest scale**:
  `MIN_WINDOW_SIZE = (1180, 820) × 0.5` (`src/lib.rs:30`). Previously the base size was
  the minimum, which silently clamped any zoom-out request.
- **Base layout dimensions are exported as constants** (`gui::BASE_WIDTH/HEIGHT`), used by
  `WINDOW_SIZE`, the preview harness and the grip math — one source of truth.
- **The menu is an `egui::Area` on `Order::Foreground`**, not a hand-painted layer
  (`src/gui/mod.rs:301`), so its buttons win hit-testing against the band cards painted
  later in the frame.
- **The default is per installation, not per project**: `<platform data dir>/ui.json`
  (`{"scale": 1.5}`) written via `directories::ProjectDirs`, next to `presets/`. It is read
  once in `Default::default()` and seeds `EguiEditorState::from_size(WINDOW_SIZE, ui_scale)`
  (`src/lib.rs:56,72`), because `EguiEditorState` has no public zoom setter.
- **GUI-thread only.** `UiSettings` performs file I/O from the editor; `process()` is
  untouched, so the `rtrb` / `AtomicF32` / allocation-free rules still hold
  ([[Threading and Real-Time Safety]]).

## Consequences

- ✅ Serum-compatible behaviour with no new dependencies (`directories`, `serde`,
  `serde_json` are already used by the preset manager) and no framework bumps.
- ✅ Zoom presets, continuous grip scaling and persistence are three small, independent
  pieces; each can be removed without disturbing the layout.
- ⚠️ **VST3 host refusal is only logged.** `resizeView` failure is a `nice_warn!`
  (`nice-plug-0.3.0/src/wrapper/vst3/view.rs:275-281`) and the child HWND stays at the new
  size, so a host that ignores the request may clip the UI. CLAP reverts the size itself.
  The zoom factor is *not* rolled back in that case — recorded as tech debt.
- ⚠️ The saved default is global per machine: two instances cannot hold different scales
  across restarts, and a preset cannot carry a scale. This matches "set as default" in
  Serum, and keeps DAW project state free of cosmetic data.
- ⚠️ `egui`'s own `Options::zoom_with_keyboard` (`Ctrl` `+`/`-`/`0`) remains enabled; it
  mutates the same zoom factor outside the menu, so the menu's "current" readout and the
  "already the default" test stay correct but can be reached by keyboard.

## Alternatives considered

- **OS border / right-click-to-resize:** impossible for a `WS_CHILD` editor; rejected.
- **`nice_plug_egui::resizable_window::ResizableWindow`:** sends `ViewportCommand::InnerSize`
  (a logical canvas change). With the fixed-rect page this only adds whitespace instead of
  scaling, so it was not used.
- **Manual metrics scaling** (multiply every spacing/font by a factor): duplicates what
  `egui` already does and breaks `ScrollArea`/`Area` geometry; rejected.
- **Persisting scale in host plugin state:** would make the scale part of the DAW project
  and fire on every project load; rejected in favour of a prefs file.

## Related

[[UI Overview]] · [[ADR-0004 Explicit Rectangle GUI Layout]] · [[ADR-0002 egui Editor Replacing Slint]] ·
[[Threading and Real-Time Safety]] · [[Known Bugs and Technical Debt]]
