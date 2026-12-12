---
title: DSP Experiment
role: template
verification: proposal
---

<!--
Copy to: knowledge/03 - DSP Research/Experiments/<YYYY-MM-DD> <Experiment name>.md
(create Experiments/ folder if needed)
Use for: recording MEASUREMENTS — benchmark numbers, listening-test results, sweep
analyses, click/aliasing measurements. Distinguish measured facts from interpretation.
-->

---
title: "<YYYY-MM-DD> <Experiment name>"
type: dsp-experiment
status: planned | running | complete | abandoned
date: YYYY-MM-DD
verification: verified
verified_on: YYYY-MM-DD
machine: <OS, CPU, Rust version, sample rate used>
sources: [src/dsp/….rs, benches/dsp_benchmarks.rs, …]
---

# <Experiment name>

## Question

<The open question being measured — link the note it came from, e.g.
[[DSP Research Index]] open questions.>

## Hypothesis

<What you expect, before running anything.>

## Method

- <signal/material used: impulse, sine sweep, drum loop, white noise…>
- <tooling: criterion bench, preview bin, DAW render, external analyzer>
- <parameters under test: exact values>
- <sample rate, block size, buffer size>

```rust
// minimal code snippet / bench used, if any
```

## Results (measured — raw)

| Metric | Value | Units |
|---|---|---|
| … | … | … |

<Command output / table / pasted measurements. No interpretation in this section.>

## Interpretation

<What the numbers mean for the hypothesis; what is now verified vs. still open.>

## Decision impact

- [ ] Update note: `[[affected note]]` — new verified facts
- [ ] New ADR / ADR update needed? <yes/no>
- [ ] New tech debt or bug? <link [[Known Bugs and Technical Debt]] / [[Bug Report]]>

## Related

<DSP note under test · [[Benchmarks]] · [[Testing Overview]]>
