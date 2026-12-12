---
title: Architecture Decision Record
role: template
verification: proposal
---

<!--
Copy to: knowledge/08 - Decisions/ADR-NNNN <Short title>.md
Next number comes from knowledge/08 - Decisions/ADR Index.md — update that index too.
Use for: decisions with lasting architectural weight (framework, threading/RT strategy,
formats, pipeline, param/preset format). Not for routine fixes or visual tweaks.
-->

---
title: ADR-NNNN <Short title>
type: adr
status: proposed | accepted | superseded
date: YYYY-MM-DD        # or "inferred" for retroactive records
supersedes: []          # e.g. [ADR-0003] if applicable
verification: verified
verified_on: YYYY-MM-DD
sources: [src/…, Cargo.toml, …]
---

# ADR-NNNN: <Short title>

## Context

<The forces at play: what needs deciding, constraints, evidence from source or repo.
Cite files. State what is verified vs. assumed.>

## Decision

<The choice, stated imperatively and verifiably — what the code now does / will do.>

## Consequences

- ✅ <benefits>
- ⚠️ <costs/risks/ongoing obligations>
- ℹ️ <neutral facts future readers need>

## Alternatives considered

- <alternative> — <why rejected/deferred; or "superseded by ADR-NNNN">.

## Related

[[ADR Index]] · <affected notes: architecture/DSP/UI/build>
