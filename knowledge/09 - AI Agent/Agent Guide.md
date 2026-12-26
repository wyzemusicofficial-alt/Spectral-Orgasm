---
title: Agent Guide
role: ai-agent
verification: verified
verified_on: 2026-11-10
---

# Agent Guide

How an AI agent (or new human contributor) should work in this repository.
Read this **before** changing anything. The shorter operational rules live in the
repo-root `CONTRIBUTING.md`; this note explains the *why* and points at the detail docs.

## Before touching code

1. Read [[Project Status]] — where the project stands right now.
2. Read [[Codebase Architecture]] + [[Audio Signal Flow]] — what runs where.
3. Read [[Threading and Real-Time Safety]] — the hard constraints on `process()`.
4. Skim [[Documentation Discrepancy Log]] — **root Markdown files lie** (Slint-era
   claims); trust `src/` over prose.
5. If the change is architectural, check [[ADR Index]] for precedent — and plan a new
   ADR if you're changing a decision.

## The non-negotiables (source: repo instructions + code)

| Rule | Detail doc |
|---|---|
| `process()` stays allocation-free and lock-free | [[Threading and Real-Time Safety]] |
| Audio→GUI data only via `rtrb` or atomics | [[ADR-0003 Lock-Free rtrb Analyzer Bridge]] |
| The real deliverable is `cargo xtask bundle spectral_orgasm --release`, not `cargo build` | [[Development Workflow]] |
| Verify bundle timestamps after building | [[Build Guide]] |
| `nice-plug` ≠ upstream `nih-plug` — check the crate, not nih-plug docs | [[ADR-0001 nice-plug Framework]] |
| Never rename `#[id = …]` params casually (breaks automation + presets) | [[Parameter Architecture]] |
| Fixed-rect GUI layout discipline (no nested auto-layout) | [[ADR-0004 Explicit Rectangle GUI Layout]] |
| Don't overwrite knowledge/ claims without re-verifying source | [[Vault Conventions]] |

## Change workflow

```
inspect source → plan → edit code → cargo test → cargo xtask bundle --release
   → timestamp-verify → update affected vault notes → log discrepancies
   → ADR if architectural → Bug Report if broken → Session Handoff if long
```

- **Doc updates ride with the change** — see [[Documentation Workflow]].
- **Verification status must be honest** — set `verification:` frontmatter
  (`verified` / `derived` / `unverified` / `proposal`) per [[Vault Conventions]].
- **Never claim success from compilation alone** (repo instruction: bundle + verify).
- Bug suspicion → reproduce if possible → [[Bug Report]] → link from
  [[Known Bugs and Technical Debt]].

## Where to find things (fast lookup)

| I need to… | Read |
|---|---|
| understand a DSP block | [[DSP Research Index]] |
| change a parameter | [[Parameter Architecture]] + [[Theme and Widgets]] |
| change UI look/layout | [[Theme and Widgets]] + [[UI Overview]] |
| know what's broken/owed | [[Known Bugs and Technical Debt]] |
| know what's next | [[Current Priorities]] |
| build/bundle/install | [[Build Guide]] |
| write a doc/template | [[Documentation Workflow]], `99 - Templates` |
| hand off to the next session | [[Session Handoff]] (template) + `09 - AI Agent/Session Handoffs/` |

## Scope discipline

- Change only what the task requires — this vault's establishing task, for example, was
  explicitly limited to `knowledge/` + `AGENTS.md` and touched nothing else.
- Deleting repo leftovers (`*.bak`, legacy DLLs, stale root docs) needs **owner
  approval** — flag, don't remove ([[Known Bugs and Technical Debt]] #7/#8).
- Proposals are welcome, but mark them `proposal` — never present a proposal as
  implemented behaviour.

## Related

[[Documentation Workflow]] · [[Vault Conventions]] · [[Agent Guide]] ·
[[Session Handoff]] · repo-root `CONTRIBUTING.md`
