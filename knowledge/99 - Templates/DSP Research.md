---
title: DSP Research
role: template
verification: proposal
---

<!--
Copy to: knowledge/03 - DSP Research/<Topic>.md
Use for: describing a DSP algorithm/block as implemented (or as proposed).
Set verification honestly: verified (read the code) / proposal (not implemented).
-->

---
title: <Topic — must be unique vault-wide>
role: dsp
verification: verified | derived | unverified | proposal
verified_on: YYYY-MM-DD
sources: [src/dsp/….rs, …]
---

# <Topic>

**Code:** `src/dsp/<file>.rs` (`<Type>`).
**Status:** <verified against source YYYY-MM-DD | proposal — not implemented>.

## Purpose

<What this block does and where it sits in the chain.>

## Topology / structure

```
<input> → … → <output>
```

## Algorithm (verified — transcribe, don't guess)

1. <step>
2. <step>

## Parameters & limits

| Setting | Range | Default | Enforcement |
|---|---|---|---|
| … | … | … | … |

## Sample-rate & update behaviour

<How coefficients/delays recompute; change guards; epsilon thresholds.>

## Safety / robustness

<Clamps, denormal flushing, non-finite guards, allocation behaviour.>

## Tests & benchmarks

<Which tests/benches cover it — link [[Testing Overview]] / [[Benchmarks]].>

## Open questions (proposal / unverified)

- <things not measured — use [[DSP Experiment]] to record measurements>

## Related

[[DSP Research Index]] · [[Audio Signal Flow]] · <other notes>
