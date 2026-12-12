---
title: Development Task
role: template
verification: proposal
---

<!--
Copy to: knowledge/04 - Development/Tasks/<YYYY-MM-DD> <Task>.md  (create Tasks/ folder)
Use for: any implementation task of meaningful size.
-->

---
title: "<YYYY-MM-DD> <Task name>"
type: development-task
status: planned | in-progress | blocked | done
date: YYYY-MM-DD
verification: proposal
---

# <Task name>

## Goal

<1–3 sentences: what will exist/be different when done.>

## Why

<Evidence/links: [[Current Priorities]], [[Known Bugs and Technical Debt]] #N, ADR, user request.>

## Scope

- **In:** <files/areas this touches>
- **Out:** <explicitly not touching — e.g. dependencies, DSP behaviour, build config>

## Constraints

<Hard rules that apply: RT-safety ([[Threading and Real-Time Safety]]), param IDs
([[Parameter Architecture]]), layout discipline
([[ADR-0004 Explicit Rectangle GUI Layout]]), bundle-not-build
([[Development Workflow]]), etc.>

## Plan

- [ ] <step 1 — inspect/verify X first>
- [ ] <step 2 — implement>
- [ ] <step 3 — validate: cargo test / bundle + timestamp / preview / DAW>
- [ ] <step 4 — update vault notes affected>

## Validation (fill in when run)

| Check | Command / method | Result |
|---|---|---|
| tests | `cargo test` | |
| bundle | `cargo xtask bundle spectral_orgasm --release` + timestamp check | |
| manual | <preview / DAW> | |

## Doc impact

- [ ] Notes to update: <list>
- [ ] New ADR needed? <yes/no — link or next number from [[ADR Index]]>
- [ ] Discrepancy logged? <link [[Documentation Discrepancy Log]] row if any>

## Outcome

<What actually happened; deviations from plan; follow-ups.>
