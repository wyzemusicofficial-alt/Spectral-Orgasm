---
title: Session Handoff
role: template
verification: proposal
---

<!--
Copy to: knowledge/09 - AI Agent/Session Handoffs/YYYY-MM-DD_HH-MM_Session-Handoff.md
(Persistent Session Handoff Protocol — filename format is mandatory.)
Write one BEFORE context runs low; keep it consistent with Project Status and other notes.
Link to existing notes instead of duplicating their content.
-->

---
title: "Session Handoff YYYY-MM-DD HH-MM — <topic>"
type: session-handoff
project: spectral_orgasm (nice-plug VST3/CLAP)
working_directory: "<absolute path>"
date: YYYY-MM-DD
time: HH-MM
status: in-progress | complete
verification: verified
---

# Session Handoff — <topic>

## 1. Project & session context

- **Project / working directory:** …
- **Session objective:** …
- **Relevant files & systems:** …

## 2. Completed work

- <changes; files created/modified/deleted — explicitly confirm scope limits respected>
- <tests/builds performed and their results, e.g. `cargo test` → N passed / exit 0>

## 3. Current working state

- **Implementing now:** …
- **Investigated but unfinished:** …
- **Exact stopping point:** <the very next action>

## 4. Technical discoveries

- <codebase/DSP/architecture/dependency findings — link the full note where possible,
  e.g. "see [[Threading and Real-Time Safety]]" — don't re-explain it here>

## 5. Decisions

- <what was decided and why; alternatives where relevant; ADR numbers if written>

## 6. Outstanding work

- <remaining tasks, known bugs, unresolved questions, risks — link
  [[Known Bugs and Technical Debt]] / [[Current Priorities]] for standing lists>

## 7. Immediate next steps (numbered, actionable)

1. …
2. …

## 8. Important files

| Path | Why it matters |
|---|---|
| … | … |

## Consistency check (do before saving)

- [ ] Doesn't contradict [[Project Status]] / affected notes (update them if it would)
- [ ] Test/build results recorded in [[Testing Overview]] (or noted as pending)
- [ ] New bugs → [[Known Bugs and Technical Debt]]; new decisions → [[ADR Index]]
