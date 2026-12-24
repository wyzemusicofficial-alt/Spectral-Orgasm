# Plan: per-band parameter view (candidate 7)

The owner asked to run it without stops (2026-12-25). Design and reasons: ADR-0021.

| Step | What |
|---|---|
| 1 | Screenshot the editor with every parameter distinct, sections open (temporary probe) |
| 2 | Add `bands()`; snapshot, band cards, envelope and comb sections loop over it |
| 3 | Gates, then compare screenshots pixel by pixel |

Unchanged: parameter IDs, ranges, state, preset files, DSP output, latency, look, widget ids.
