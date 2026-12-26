# Documentation

This folder contains the project's build notes and historical engineering records. The
living technical documentation lives in the Obsidian-style vault under
[`../knowledge/`](../knowledge/README.md); start at
[`knowledge/00 - Dashboard/Home.md`](../knowledge/00%20-%20Dashboard/Home.md).

## Guides

- [Build and export guide](build-and-export.md) — building, bundling and verifying plugin
  artifacts.
- [Contributing](../CONTRIBUTING.md) — development setup, real-time safety rules and PR
  process.
- [Changelog](../CHANGELOG.md) — release history.

## Technical Knowledge Vault

The `knowledge/` vault holds architecture notes, DSP research, parameter reference,
testing/quality notes, ADRs, session handoffs and templates. It is plain Markdown with
wikilinks and can be read in any editor or opened as an Obsidian vault.

## Engineering Records

- `architecture/` — design plans for past refactors (band view, block snapshot, preset
  library, preset mapping).
- `hardening/` — Phase 0 DSP correctness validation and handoff notes.
- `overview/` — codebase, quality and UI review reports and remediation plan.
- `proposals/` — DSP and feature proposals.
- `bench_baseline.md`, `bench_after.md`, `oversampling_measurement.md` — benchmark and
  measurement records.

These records describe the state of the project at the time they were written; verify
current facts against source and the `knowledge/` vault.
