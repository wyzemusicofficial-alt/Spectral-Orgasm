---
title: ADR-0019 Preset Mapping From The Parameter Map
type: adr
status: accepted
date: 2026-12-24
supersedes: []
verification: verified
verified_on: 2026-12-24
sources: [src/presets/format.rs, src/params.rs, tests/preset_mapping.rs, tests/fixtures/preset_mapping/]
---

# ADR-0019: Preset Mapping From The Parameter Map

## Context

`Preset::from_params` and `Preset::apply` each named all 57 parameters by hand. A parameter
forgotten in both lists could leave the tests green.

## Decision

Both walk `param_map()` through one private function, `typed_params`, in
`src/presets/format.rs`. The JSON value type follows the parameter kind.

- `typed_params` holds the module's only `unsafe`: it turns `ParamPtr` into a reference that
  lives no longer than the borrow of the parameter set.
- Loading sends all floats, then all bools, then all ints, each in declaration order.

## Consequences

- ✅ A new float, bool or int parameter is saved and loaded with no preset code.
- ✅ Saved bytes are unchanged, and every loaded value is the same.
- ⚠️ Solo and bypass gestures are now sent before `safety_clip`, `dc_blocker` and
  `clip_soft` (accepted by the owner).
- ⚠️ Declaration order in `params.rs` now also sets the gesture order.
- ⚠️ An enum parameter would be skipped; `tests/preset_mapping.rs` fails if that happens.
- ⚠️ A new parameter changes the reference files in `tests/fixtures/preset_mapping/`, which
  must be regenerated on purpose. `*.log` and `*.txt` are git-ignored, hence `.gestures`.

## Alternatives considered

- One typed hand list in `params.rs`: no `unsafe`, but a parameter can still be forgotten.
- Keep the old switch order with a named exception: keeps a hand list in preset code.

## Related

[[ADR Index]] · [[Preset System]] · [[Parameter Architecture]]
