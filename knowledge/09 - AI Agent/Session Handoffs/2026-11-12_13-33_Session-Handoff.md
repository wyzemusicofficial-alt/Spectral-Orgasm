---
title: "Session Handoff 2026-11-12 13-33 — GUI scale (Serum-style title menu + corner grip + persisted default)"
type: session-handoff
project: spectral_orgasm (nice-plug VST3/CLAP)
working_directory: "C:\Users\AnonGamer1\Documents\vst_plugin_making_session\nice-plug_(project)\spectral_orgasm"
date: 2026-11-12
time: 13:33
status: complete
verification: verified
---

# Session Handoff — 2026-11-12 13:33 — GUI scale, Serum-style

## 1. Project & session context

- **Project:** `spectral_orgasm` — 3-band transient shaper VST3+CLAP, Rust, `nice-plug` 0.3
  + `nice-plug-egui` 0.4 / `egui` 0.36 (no Slint).
- **Session objective:** owner asked for Serum-2-style window resizing. Research showed the
  real Serum behaviour is a **logo menu with zoom percentages + "Set N% as default"** plus a
  **corner drag** — not a right-clickable window border. Owner approved the full
  implementation.
- **Outcome:** implemented, tested, bundled, documented here.

## 2. Completed work

- **New `src/gui/settings.rs`** — `UiSettings { scale }` persisted to
  `<platform data dir>/ui.json` via `directories::ProjectDirs` (same dir as `presets/`).
  `MIN_UI_SCALE = 0.75`, `MAX_UI_SCALE = 2.0`,
  `UI_SCALE_STEPS = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0]`, `clamp_scale` (non-finite → 1.0),
  best-effort `load()`/`save()` (read-only dir must not break the editor). 5 unit tests.
- **`src/lib.rs`** — `WINDOW_SIZE` now derived from `gui::BASE_WIDTH/BASE_HEIGHT`;
  new `MIN_WINDOW_SIZE = base × MIN_UI_SCALE` used by
  `ResizeHint::resizable().with_min_logical_size(...)` (previously the *base* size was the
  minimum, which silently clamped every zoom-out request);
  `UiSettings::load()` feeds both `SpectralOrgasmEditor::new(..., ui_scale)` and
  `EguiEditorState::from_size(WINDOW_SIZE, ui_scale)` (that struct has no public zoom
  setter, so the persisted value must be supplied at construction).
- **`src/gui/mod.rs`** — title is now an interactable `Sense::click` region with a ▾ chevron
  and hover underline; `gui_scale_menu` is an `egui::Area` on `Order::Foreground`
  (`movable(false)`) listing the six steps + "Set N% as default" / "Already the default";
  `ui_scale_grip` is a 20 px bottom-right handle drawn **outside** the scroll area,
  `target = current × (1 + drag_delta.x / BASE_WIDTH)` rounded to 1 %.
  New state: `gui_menu_open`, `ui_scale_default`. Footer now ends "DRAG CORNER TO SCALE".
- **`src/bin/preview.rs`** — loads the saved scale, passes it to the editor and to
  `EguiWindowSettings::with_zoom_factor`, `with_resizable(true)`.
- **Verification:** `cargo check --all-targets` clean (no warnings); **`cargo test` 20 passed /
  0 failed**; `cargo xtask bundle spectral_orgasm --release` exit 0, both artifacts refreshed
  (`target/bundled/Spectral Orgasm.clap` and `.vst3`, 7 706 624 B, 2026-11-12 13:36).
- **`src/gui/theme.rs`** — `paint_text` now **returns the painted `Rect`** so the header can
  hug the ▾ chevron and the click target to the real text width instead of a fixed guess
  (return value ignored at the other ~20 call sites).
- **Vault:** new [[ADR-0007 GUI Scale via Zoom Factor]]; [[ADR Index]] (next = 0008);
  [[UI Overview]] (window sizes, section order, new "GUI scale" section, state fields);
  [[Project Status]] (GUI bullet, `gui/settings.rs`, 20 tests); [[Testing Overview]]
  (5 new tests + new run record); [[Known Bugs and Technical Debt]] #14 (VST3 resize risk).

## 3. Current working state

- **Implementing now:** nothing — feature complete and bundled.
- **Changes are uncommitted** in the working tree (no commit/push was requested).
- **Not smoke-tested interactively** — no GUI could be driven from this session. The menu,
  the grip and the reopen-persistence path were verified by reading code only.

## 4. Technical discoveries

- **"Right-click the window border" is impossible for a plugin editor.** `baseview` creates
  a frameless `WS_CHILD` HWND (`baseview-0.3.2/src/wrappers/win32/style.rs:11-15`): no
  non-client area → nothing to hit-test, no OS resize loop. Only plugin→host resizes exist.
- **`egui::Context::set_zoom_factor` already routes to the host.** `egui-baseview-0.7.0`
  multiplies the logical size by the new zoom (`src/window.rs:611-614`) and `nice-plug`
  forwards it as VST3 `IPlugFrame::resizeView` (`vst3/view.rs:272`) or CLAP
  `host_gui.request_resize` (`clap/wrapper.rs:2915`). No feedback loop: only the
  host-initiated direction sets baseview's `originate_host_resize` guard.
- **A window resize is not a scale.** `nice_plug_egui::resizable_window::ResizableWindow`
  sends `ViewportCommand::InnerSize`, i.e. it changes the logical canvas; with this
  fixed-rect page that only adds whitespace. Hence the grip drives zoom instead, and the
  type is deliberately unused.
- **`egui`'s `Options::zoom_with_keyboard` (default `true`)** means `Ctrl` `+`/`-`/`0`
  already changed the zoom before this feature; the menu reads the live value so both stay
  consistent.
- **VST3 refusal is only logged** (`nice_warn!`, `vst3/view.rs:275-281`); the child keeps
  the requested size, so a stubborn host could clip the UI. CLAP reverts properly.
  Recorded as tech debt #14.

## 5. Decisions

- **Scale = zoom factor, not window size** (matches Serum; keeps the fixed-rect layout
  intact) — [[ADR-0007 GUI Scale via Zoom Factor]].
- **Default is per installation (`ui.json`), never host/project state** — mirrors Serum's
  behaviour and keeps cosmetic data out of DAW projects.
- **Menu on a foreground `Area`**, not a hand-painted layer, so its buttons win hit-testing
  against the band cards painted later in the frame.
- **Range 75–200 %** with a min window size of base × 0.75 so zoom-out is never clamped.

## 6. Outstanding work

- **Interactive smoke test** in `cargo run --release --bin preview` and in a DAW:
  open the title menu, pick 75 %/200 %, drag the grip, click "Set as default", close and
  reopen to confirm the persisted scale. Nothing about this was exercised here.
- **VST3 host that refuses `resizeView`** — tech-debt #14 (would need size verification +
  zoom rollback).
- Standing lists: [[Known Bugs and Technical Debt]], [[Current Priorities]].

## 7. Immediate next steps (numbered, actionable)

1. Run `cargo run --release --bin preview`, click the title, try each step and the grip.
2. In a DAW (VST3 and CLAP), repeat; confirm the host window follows the zoom and that
   reopening the plugin restores the default from `ui.json`.
3. If a host clips (tech-debt #14), implement rollback: compare the achieved logical size
   with the requested one and revert `set_zoom_factor`.
4. Commit the working tree when the owner is satisfied (nothing is committed yet).

## 8. Important files

| Path | Why it matters |
|---|---|
| `src/gui/settings.rs` | `UiSettings`, scale constants, `ui.json` I/O, 5 tests |
| `src/gui/mod.rs` | clickable title, `gui_scale_menu`, `ui_scale_grip`, new state fields |
| `src/gui/theme.rs` | `paint_text` returns its painted rect (chevron/underline alignment) |
| `src/lib.rs` | `BASE_WIDTH/HEIGHT`-derived `WINDOW_SIZE`, `MIN_WINDOW_SIZE`, `ui_scale` seeding |
| `src/bin/preview.rs` | preview honours the saved scale + is resizable |
| `knowledge/08 - Decisions/ADR-0007 GUI Scale via Zoom Factor.md` | the decision record |
| `knowledge/05 - UI and Design/UI Overview.md` | window/scale behaviour + section order |

## Consistency check

- [x] Doesn't contradict [[Project Status]] / affected notes (all updated this session)
- [x] Test/build results recorded in [[Testing Overview]]
- [x] Scope note: this session **did** touch code (GUI only — `process()` untouched, so the
      `rtrb`/`AtomicF32`/allocation-free rules are unaffected)
- [x] New ADR written ([[ADR-0007 GUI Scale via Zoom Factor]])
