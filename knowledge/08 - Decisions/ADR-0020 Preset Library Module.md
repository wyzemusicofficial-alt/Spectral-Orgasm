---
title: ADR-0020 Preset Library Module
type: adr
status: accepted
date: 2026-12-25
supersedes: []
verification: verified
verified_on: 2026-12-25
sources: [src/presets/library.rs, src/gui/preset_bar.rs, src/gui/desktop.rs]
---

# ADR-0020: Preset Library Module

## Context

The preset strip mixed drawing with preset behaviour, over a manager wrapped in an
`Arc<Mutex<_>>` that only the GUI thread ever used.

## Decision

- `PresetLibrary` owns the folder, the sorted list and the selection, and refreshes the list
  after every change. It replaces `PresetManager` and `SharedPresetManager`.
- No lock: one owner on one thread.
- The OS file window and file manager live in `src/gui/desktop.rs`.

## Consequences

- ✅ List and selection rules are in one place, testable without egui.
- ✅ `preset_bar.rs` draws and passes on clicks.
- ⚠️ A second thread that needs presets would have to be given one deliberately.
- ⚠️ `PresetManager` and `PresetInfo` are no longer public in the crate.

## Alternatives considered

- Keep the manager and add a separate list/selection type over it: an extra module that only
  passes calls through.
- Put the file window behind the library: it would then depend on egui and the window handle.

## Related

[[ADR Index]] · [[Preset System]]
