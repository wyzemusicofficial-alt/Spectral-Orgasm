---
title: Vault Conventions
role: ai-agent
verification: verified
verified_on: 2026-11-10
---

# Vault Conventions

Format rules for this vault so that humans (Obsidian), plain-text readers, and other AI
models all get the same, trustworthy picture.

## Structure

```
knowledge/
├── README.md                 # entry point + folder map
├── 00 - Dashboard/           # Home, Project Status
├── 01 - Product/             # what the plugin is for
├── 02 - Architecture/        # how the code is built
├── 03 - DSP Research/        # algorithm notes (per DSP block)
├── 04 - Development/         # workflow, priorities, bugs, discrepancy log, handoffs/
├── 05 - UI and Design/       # editor docs
├── 06 - Testing and Quality/ # tests, benches
├── 07 - Build and Release/   # build, bundling, installer, macOS
├── 08 - Decisions/           # ADR index + ADR-NNNN notes
├── 09 - AI Agent/            # agent/workflow docs + Session Handoffs/ (protocol handoffs)
├── 99 - Templates/           # note templates
├── Attachments/              # images/binary attachments (Obsidian default folder name)
└── .obsidian/app.json        # minimal Obsidian config (created on vault setup)
```

Folder names are exact (including the `Attachments` spelling). Notes live in the folder
matching their `role:`.

## File & link format

- **Standard Markdown + YAML frontmatter + `[[Wikilinks]]`** — readable by Obsidian
  *and* by non-Obsidian consumers (wikilinks are plain text; target = filename without
  `.md`).
- Wikilinks use the **note title as filename**, e.g. `[[Threading and Real-Time Safety]]`
  → `02 - Architecture/Threading and Real-Time Safety.md`. Titles are unique vault-wide
  (enforced when the vault was built — keep them unique when adding notes).
- No `.obsidian/` plugins/workspace state is relied on; the vault works without Obsidian.
- Attachments (if any) go to `Attachments/` and are linked with normal Markdown paths.

## Frontmatter (every note)

```yaml
---
title: <exact filename without .md>
role: <dashboard|product|architecture|dsp|development|ui|quality|build|decisions|ai-agent|template|session-handoff|adr>
verification: verified | derived | unverified | proposal
verified_on: YYYY-MM-DD        # date of last source verification
sources: [path/from/repo, …]   # where the claims came from (recommended)
---
```

Templates may add fields (`status`, `test_run`, `date`, `agent`, …).

## The `verification:` vocabulary (important)

| Value | Meaning | Example |
|---|---|---|
| `verified` | checked directly against source/artifacts on `verified_on` | "comb buffer is 10 000 samples" |
| `derived` | reasoned from verified facts, but not directly stated/measured | priority lists inferred from repo evidence |
| `unverified` | plausible, stated in an old doc or by someone, but **not** checked against code | README claims about toolchain versions |
| `proposal` | an idea for future work — **not implemented** | "add `assert_no_alloc` back" |

Rules:
- Never upgrade `unverified`/`derived` to `verified` without re-reading the source (and
  updating `verified_on` + `sources`).
- Never present `proposal` content as current behaviour.
- When reality changes (code edit, new test run), **downgrade or refresh** stale
  `verified` notes rather than letting them rot.

## Provenance & stale-source policy

- Authoritative: `src/`, `Cargo.toml`/`Cargo.lock`, `xtask/`, `benches/`, `installer.iss`,
  workflows, and `nih-plug-build-inspired-export-instructions.md` (build discipline).
- Known-stale root docs (README Slint sections, `Spectral_Orgasm_MEMORY.md`, finished
  prompts, redesign docs): see [[Documentation Discrepancy Log]] — **never copy from
  them without checking code**; log rather than edit them.
- **Task briefs, prompts and instructions supplied to an agent may repeat the same stale
  claims** (e.g. "the GUI uses Slint", "the project uses `assert_no_alloc`"). They are
  not evidence: verify against `Cargo.toml` / `src/` exactly like the root docs. Current
  truth: `egui` 0.36 + `nice-plug-egui` 0.4, no `assert_no_alloc` in the manifest.
- ADRs written retroactively carry `date: inferred`.

## Quality bar

- No empty/placeholder notes (establishing-session constraint).
- Every substantive claim either cites `sources:` or is clearly marked `proposal`.
- Prefer tables + short sections so partial reads still inform.
- Update [[Project Status]] and affected notes when state changes; hand off long tasks.

## Related

[[Documentation Workflow]] · [[Agent Guide]] · [[README|Knowledge Vault README]] ·
[[Documentation Discrepancy Log]]
