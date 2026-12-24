---
title: ADR-0021 Band Parameter View
type: adr
status: accepted
date: 2026-12-25
supersedes: []
verification: verified
verified_on: 2026-12-25
sources: [src/params.rs, src/snapshot.rs, src/gui/mod.rs, src/gui/widgets/band_card.rs]
---

# ADR-0021: Band Parameter View

## Context

The low, mid and high parameter lists were typed out separately in the block snapshot, the band
cards, the envelope section and the comb section.

## Decision

`SpectralOrgasmParams::bands()` returns three borrowed `BandParams` in low, mid, high order, and
all four users loop over it. The parameter declarations stay flat.

## Consequences

- ✅ A new per-band parameter is listed once.
- ✅ A band mix-up is caught by one test (`each_band_hands_out_its_own_parameters`).
- ✅ No allocation or index: safe in `process()`.
- ⚠️ A new per-band parameter must be added to `BandParams` by hand; nothing forces it.

## Alternatives considered

- Nested parameter groups: would change how IDs are declared, risking saved projects.
- Look up one band by index: adds an out-of-range case the fixed array avoids.

## Related

[[ADR Index]] · [[Parameter Architecture]] · [[ADR-0018 Block Snapshot Module]]
