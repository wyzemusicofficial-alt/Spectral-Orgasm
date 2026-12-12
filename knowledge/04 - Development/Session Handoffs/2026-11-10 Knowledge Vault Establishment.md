---
title: 2026-11-10 Knowledge Vault Establishment
type: session-handoff
date: 2026-11-10
agent: OpenCode (MiMo)
status: complete
verification: verified
---

# Session Handoff — 2026-11-10 — Knowledge vault established + Rust toolchain set up

## What this session was asked to do
Create the `knowledge/` Obsidian vault documenting the *actual* Spectral Orgasm codebase,
set up project-level `AGENTS.md`, and (separately) install Rust for future builds.

## What was done

1. **Full read-only inspection** of the repo (Cargo.toml/lock, all of `src/`, `xtask`,
   benches, installer, workflows, root Markdown). No application code, dependencies, DSP
   or build config were changed.
2. **Vault created** at `knowledge/` — 12 folders (00–09, 99, Attachments), index notes,
   25+ populated notes, 7 templates, `knowledge/README.md`, `.obsidian/app.json`.
3. **`AGENTS.md` created** at repo root (concise agent workflow + hard constraints +
   stale-file warnings). No `AGENTS.md` existed before.
4. **Rust installed**: rustup stable **1.99.1** at `%USERPROFILE%\.cargo\bin` (not on the
   interactive PATH of every shell — use the full path if `cargo` isn't found).
5. **MSVC gap found & addressed:** VS 2022 Community existed *without* the C++ workload
   → `setup.exe modify … --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended`
   launched elevated (needs UAC approval; exit codes: 87 = bad arg `--wait`, 5007 =
   must run elevated from the start). **Installed successfully (exit 0)** — `vswhere`
   confirms VC tools at `C:\Program Files\Microsoft Visual Studio\2022\Community`.
6. **`cargo test` verified green:** first attempt failed with `linker 'link.exe' not
   found` (pre-workload); after the workload install, `cargo test` → **15 passed,
   0 failed, exit 0** (Rust 1.99.1, MSVC). Recorded in [[Testing Overview]] and
   [[Project Status]].

## Key findings future sessions must know

- **The project is on egui, not Slint.** `README.md` and `Spectral_Orgasm_MEMORY.md` are
  stale (both still describe slint/build.rs/assert_no_alloc/ringbuf/plotters). Full table:
  [[Documentation Discrepancy Log]].
- `nih-plug-build-inspired-export-instructions.md` is the **accurate** build-discipline
  file; treat it as authoritative alongside [[Development Workflow]].
- RT constraints are convention-only (no `assert_no_alloc`): see
  [[Threading and Real-Time Safety]].
- Suspect #1 to investigate next: editor-reopen `unwrap()` panic risk
  ([[Known Bugs and Technical Debt]] #1).

## State of the machine

- Rust 1.99.1 ✅ · MSVC VCTools workload + Windows SDK ✅ (installed this session,
  verified with `vswhere -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64`).
- `cargo test` **green: 15/15 pass (exit 0)** recorded ✅ — done; `cargo bench` not run
  (recorded as gap in [[Benchmarks]]); no DAW load test (recorded in [[Project Status]]).
- No `git` in the agent shell; repo history not inspected.

## Immediate next steps (suggested)

1. Run `cargo bench` (and optionally a bundle + DAW smoke test) and paste results into
   [[Benchmarks]] / [[Testing Overview]] / [[Project Status]].
2. Owner decision on fixing stale `README.md`/`MEMORY` (rows 1–2 in
   [[Documentation Discrepancy Log]]).
3. Reproduce tech-debt #1 (reopen editor) and file via [[Bug Report]].
