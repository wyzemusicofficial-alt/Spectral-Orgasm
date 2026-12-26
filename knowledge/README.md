# Spectral Orgasm — Knowledge Vault

This folder is the project's persistent knowledge base: technical documentation, research,
development history and AI-agent context for the **Spectral Orgasm** audio plugin
(`spectral_orgasm`, Rust, VST3/CLAP).

## Using it with Obsidian

Open **this folder** (`knowledge/`) as an Obsidian vault. Notes are standard Markdown with
YAML frontmatter and `[[wikilinks]]` — no plugins required.

## Using it without Obsidian (humans and AI agents)

- Start at **`00 - Dashboard/Home.md`** — the index; every other note is reachable from there.
- `[[Wikilink]]` references resolve to a file of that name anywhere in the vault
  (e.g. `[[Audio Signal Flow]]` → `02 - Architecture/Audio Signal Flow.md`).
- Frontmatter `verification:` field distinguishes fact from speculation:
  - `verified` — checked directly against source code (with file references)
  - `derived` — inferred from code, tests or build artifacts
  - `unverified` — stated but not yet confirmed
  - `proposal` — a plan, not implemented
- Contributors and AI agents: read `../CONTRIBUTING.md` first; then `09 - AI Agent/Agent Guide.md`.

## Layout

| Folder                 | Contents                                            |
|------------------------|-----------------------------------------------------|
| `00 - Dashboard`       | Entry point, project status                         |
| `01 - Product`         | What the plugin is, feature inventory               |
| `02 - Architecture`    | Codebase, signal flow, threading, parameters, deps  |
| `03 - DSP Research`    | Algorithm notes per DSP block                       |
| `04 - Development`     | Workflow, priorities, bugs/tech debt, handoffs       |
| `05 - UI and Design`   | egui editor, theme, widgets, presets                 |
| `06 - Testing and Quality` | Tests, benchmarks, coverage gaps                |
| `07 - Build and Release`  | Build, bundling, installer, macOS                 |
| `08 - Decisions`       | Architecture Decision Records (ADRs)                |
| `09 - AI Agent`        | How AI agents maintain and consult this vault       |
| `99 - Templates`       | Note templates for recurring doc types              |
| `Attachments`          | Images and other binary attachments                 |

Vault established: 2026-11-10.
