---
title: ADR-0002 egui Editor Replacing Slint
type: adr
status: accepted
date: inferred
verification: verified
verified_on: 2026-11-10
sources: [Cargo.toml, src/gui/, src/spectral-orgasm-redesign-prompt.md, Spectral_Orgasm_MEMORY.md, nih-plug-build-inspired-export-instructions.md]
---

# ADR-0002: Editor stack is `egui` (Slint removed)

## Context

The project previously used **Slint 1.16.1** + `slint-baseview` + `plotters` (evidence:
`Spectral_Orgasm_MEMORY.md` pins and describes it; `src/spectral-orgasm-redesign-prompt.md`
is a Slint restyle prompt referencing `.slint` files and `nice-plug-slint`; README still
says Slint). The current tree has **no `ui/` directory, no `.slint` files, no `build.rs`,
and no slint/plotters dependencies** — the editor is 100 % Rust under `src/gui/`, and
`nih-plug-build-inspired-export-instructions.md` §2 affirmatively states the project has
no build.rs and uses native egui.

## Decision (verified in code)

- GUI stack = **`egui 0.36`** (feature `default_fonts`) hosted by **`nice-plug-egui 0.4`**
  (`EguiEditor`/`EguiEditorState`/`RepaintNotifier`, baseview window underneath).
- Spectrum drawn with **native egui painter primitives** (paths/lines) — no plotters.
- All UI source lives in `src/gui/{mod,theme,widgets,analyzer}.rs`; preview harness in
  `src/bin/preview.rs` (`nice_plug_egui::EguiWindow`).

## Consequences

- ✅ One language/format for the whole UI; no codegen step; cargo watches plain `.rs`.
- ✅ Immediate-mode rendering pairs well with the fixed-rect layout decision
  ([[ADR-0004 Explicit Rectangle GUI Layout]]).
- ⚠️ The repo's **README (and MEMORY) were not fully updated** and still advertise Slint —
  actively misleading; tracked in [[Documentation Discrepancy Log]] rows 1–2.
- ⚠️ egui version is pinned by `nice-plug-egui`; UI code uses 0.36-specific APIs
  (`CornerRadius`, `StrokeKind`, `Frame::new()`) — upgrades are migrations.
- ⚠️ Visual style is code-first (hex constants in `theme.rs`) — no designer-editable
  assets.

## Alternatives considered

- Keep Slint (declarative UI, hot reload) — abandoned with the migration; the redesign
  prompt file for it is retained as history only.
- `plotters` for the spectrum — replaced by direct `PathShape` drawing (concave fill
  handled explicitly in `analyzer.rs`).

## Related

[[GUI Architecture]] · [[Theme and Widgets]] · [[Dependencies and Compatibility]] ·
[[Documentation Discrepancy Log]]
