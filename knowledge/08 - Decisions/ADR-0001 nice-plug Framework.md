---
title: ADR-0001 nice-plug Framework
type: adr
status: accepted
date: inferred
verification: verified
verified_on: 2026-11-10
sources: [Cargo.toml, src/lib.rs, nih-plug-build-inspired-export-instructions.md]
---

# ADR-0001: Build on `nice-plug` (nih-plug derivative)

## Context

The plugin needs a host framework exposing CLAP + VST3, parameter management with
smoothers, and an editor embedding path. The repo's instruction file
(`nih-plug-build-inspired-export-instructions.md`) states explicitly:
*"This project's plugin framework is `nice-plug` (crate `nice_plug_core`). It is a
fork/derivative of `nih-plug` … a distinct codebase — do not assume every nih-plug detail
carries over unchanged."* Older sibling projects used `truce` (per
`Spectral_Orgasm_MEMORY.md`); this crate migrated to `nice-plug 0.3`.

## Decision (verified in code)

- Depend on **`nice-plug = "0.3"`** + **`nice-plug-egui = "0.4"`** (locked 0.3.0/0.4.0).
- Implement `Plugin` + `ClapPlugin` + `Vst3Plugin` traits with `nice_plug::prelude::*`;
  export with `nice_export_clap!` / `nice_export_vst3!`.
- Use `nice_plug::context::gui::{GuiContext, ParamSetter}` for all GUI→host parameter
  writes (begin/set/end gesture pattern).

## Consequences

- ✅ Parameter smoothing, automation gestures, state persistence and dual-format export
  come from the framework; the crate stays small.
- ⚠️ API details **must be verified against the nice-plug crate**, not upstream nih-plug
  docs (renamed macros/subcommands possible — repo rule; the xtask is also bespoke).
- ⚠️ Framework upgrades are coupled sets (core + egui bridge + transitive baseview/
  raw-window-handle) — bump carefully, re-verify bundling ([[Dependencies and Compatibility]]).
- ℹ️ `nih-plug-build-inspired-export-instructions.md` remains the authoritative
  build-discipline document; its nih-plug references are explicitly "starting guesses".

## Alternatives considered

- Upstream `nih-plug`: mature, but the project deliberately standardized on nice-plug
  (reasoning not recorded in-repo → `derived`: likely the editor + export ergonomics
  used by this author's other projects).
- `truce`: used by sibling projects, **not** this crate (MEMORY confirms the migration).

## Related

[[ADR-0005 Single cdylib for CLAP and VST3]] · [[Codebase Architecture]] ·
[[Plugin Formats and Bundling]]
