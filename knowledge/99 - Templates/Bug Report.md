---
title: Bug Report
role: template
verification: proposal
---

<!--
Copy to: knowledge/04 - Development/Bugs/<YYYY-MM-DD> <Short title>.md  (create Bugs/ folder)
Use for: a reproduced (or clearly evidenced) defect. Also add a row/entry to
knowledge/04 - Development/Known Bugs and Technical Debt.md and link back.
-->

---
title: "<BUG-NNN> <Short title>"
type: bug-report
status: open | confirmed | fixed | wontfix | duplicate
severity: high | medium | low
confidence: reproduced | code-verified | suspected
date: YYYY-MM-DD
verification: verified | unverified
---

# BUG-NNN: <Short title>

## Summary

<One paragraph: what is wrong, from the user's or reader's perspective.>

## Environment

- Commit/files: <state — no git? describe tree date>
- OS / toolchain: <e.g. Windows 11, Rust 1.99.1, MSVC>
- Host / format: <DAW + VST3/CLAP, or preview bin, or none (code inspection)>

## Steps to reproduce

1. …
2. …
3. …

## Expected vs. actual

| | |
|---|---|
| Expected | … |
| Actual | … |

## Evidence

- <test output / screenshot path / code citation: file + function + line-ish>
- <log excerpts — code blocks>

## Suspected cause

<Verified code path analysis, clearly separated from speculation. Link
[[Documentation Discrepancy Log]] if a doc is wrong rather than the code.>

## Fix direction (proposal)

<e.g. "rebuild editor on subsequent editor() calls instead of take().unwrap()".
Must respect hard constraints: no RT allocation/locks, param IDs stable, etc.>

## Validation plan

- [ ] <reproduce before fix>
- [ ] <unit test / manual check after fix>
- [ ] <bundle + DAW smoke if user-visible>
- [ ] update [[Known Bugs and Technical Debt]] + affected vault notes

## Related

[[Known Bugs and Technical Debt]] · <affected architecture/DSP/UI note>
