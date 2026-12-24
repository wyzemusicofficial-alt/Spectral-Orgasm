---
title: Documentation Workflow
role: ai-agent
verification: verified
verified_on: 2026-11-10
---

# Documentation Workflow

How knowledge in this vault is created, updated and kept honest. Applies to humans and
agents alike. Companion notes: [[Vault Conventions]] (format), [[Agent Guide]] (code
workflow), repo-root `AGENTS.md` (short rules).

## The core loop

```
code change  ──►  update affected note(s) in the same task/PR
                 (don't leave the vault describing the old behaviour)
bug found    ──►  [[Bug Report]] + row in [[Known Bugs and Technical Debt]]
doc-vs-code  ──►  row in [[Documentation Discrepancy Log]] (and fix if approved)
decision     ──►  new ADR (see [[ADR Index]] for when)
experiment   ──►  [[DSP Experiment]] with measurements
research     ──►  [[DSP Research]] or [[Technical Research]]
long task    ──►  [[Session Handoff]] at the end (or on pause)
```

## Which note to update (quick map)

| Change touches | Update |
|---|---|
| `process()`/DSP math | the block's note in `03 - DSP Research/` + [[Audio Signal Flow]] if flow changed |
| parameters (add/rename/range) | [[Parameter Architecture]] + [[Feature Inventory]] + [[Preset System]] if IDs/preset format affected |
| threading/RT behaviour | [[Threading and Real-Time Safety]] |
| GUI structure/theme | [[UI Overview]] + [[Theme and Widgets]] |
| build/bundle/install | [[Build Guide]], [[Plugin Formats and Bundling]], [[Installer and Distribution]] |
| dependencies | [[Dependencies and Compatibility]] |
| tests/benches | [[Testing Overview]] / [[Benchmarks]] |
| anything user-visible | [[Product Overview]] / [[Feature Inventory]] |
| overall state | [[Project Status]] |

Update **status and dates** (`verified_on`, `test_run`, ADR `status`) whenever evidence
changes.

## Rules for writing/editing notes

1. **Source first.** Claims about behaviour come from `src/` (cite files in
   `sources:` frontmatter), never from README/MEMORY or older notes — those are
   exactly what the [[Documentation Discrepancy Log]] flags as stale.
2. **Honest `verification:` field** on every note — see [[Vault Conventions]].
   Derived reasoning is fine if labelled; unimplemented ideas are `proposal`.
3. **No silent deletions.** Don't overwrite or delete a note you haven't re-read;
   superseded content goes to a Discrepancy Log row, an ADR `superseded` status, or a
   dated archive line — not the void.
4. **Wikilink what you reference** (`[[Note Name]]`) so the graph and plain-text
   consumers can follow.
5. **Keep notes atomic-ish** — one topic per note; big changes split notes rather than
   growing one forever.
6. **No placeholder/empty docs.** Create a note only when it has real content
   (establishing-session constraint, still good practice).

## When a doc is *wrong* (not just stale)

- Code is right. File the row in [[Documentation Discrepancy Log]].
- If the doc is in `knowledge/` → fix it directly.
- If it's a legacy root file (README, MEMORY, prompts) → **log, don't edit**, unless the
  owner explicitly approves the rewrite (scope + their call).
- In-product GUI text that's wrong → [[Known Bugs and Technical Debt]] (user-visible).

## ADR discipline

Write one when a decision has lasting architectural weight (framework, threading,
formats, pipeline, param/preset format) — see [[ADR Index]] for the bar and the next
number. Retroactive ADRs 0001–0006 exist; their dates are marked `inferred`.

## Session continuity

- End long/complex tasks with a [[Session Handoff]] filed under
  `09 - AI Agent/Session Handoffs/YYYY-MM-DD_HH-MM_Session-Handoff.md`
  (Persistent Session Handoff Protocol; the pre-2026-11-10 note in
  `04 - Development/Session Handoffs/` predates that convention and stays as history).
- Handoffs must state: what changed, what was verified, what's pending, environment
  quirks discovered, and the immediate next steps.
- Before resuming: [[Project Status]] → latest handoff → [[Known Bugs and Technical Debt]].

## Related

[[Vault Conventions]] · [[Agent Guide]] · [[ADR Index]] ·
[[Documentation Discrepancy Log]] · [[Session Handoff]]
