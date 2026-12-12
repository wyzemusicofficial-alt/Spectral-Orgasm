---
title: Technical Research
role: template
verification: proposal
---

<!--
Copy to: knowledge/03 - DSP Research/ or the relevant section as
<YYYY-MM-DD> <Topic> Research.md  (or 04 - Development/ for process/tooling research)
Use for: research that is NOT about this repo's own DSP code — external crates, host
behaviour, standards (CLAP/VST3), tooling, techniques under consideration.
verification: verified here means "the findings were verified against primary sources";
the *option/decision* itself is still proposal until adopted.
-->

---
title: "<Topic> Research"
type: technical-research
status: draft | complete
date: YYYY-MM-DD
verification: verified | unverified
verified_on: YYYY-MM-DD
sources: [<URLs, crate docs, source files, spec sections>]
---

# <Topic> Research

## Question / need

<Why this research was started — link the note/task that raised it.>

## Findings (with sources)

| # | Finding | Source | Confidence |
|---|---|---|---|
| 1 | … | <URL / doc / code> | verified / unverified |

## Options considered

| Option | Pros | Cons | Fits constraints? |
|---|---|---|---|
| … | … | … | <RT-safe? build-pipeline impact?> |

## Recommendation (proposal)

<What to do if adopted — clearly marked proposal until an ADR or task adopts it.>

## Impact on this project if adopted

- Code areas touched: …
- Constraints affected: <[[Threading and Real-Time Safety]], [[Dependencies and Compatibility]],
  bundle pipeline, preset/param compatibility>
- Doc updates required: …

## Open questions

- …

## Related

<originating note · [[ADR Index]] if a decision results · [[Current Priorities]]>
