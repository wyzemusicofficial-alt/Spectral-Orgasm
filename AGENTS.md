# AGENTS.md — Instructions for AI Agents (OpenCode / Claude / etc.)

**Project:** `spectral_orgasm` — "Spectral Orgasm", a 3-band transient shaper audio plugin
(VST3 + CLAP) written in Rust. License: GPL-3.0-only. Author: J-HYE.

**Knowledge vault:** the `knowledge/` folder at the repo root is an Obsidian-style vault of
verified technical documentation. It is the project's source of truth for architecture,
DSP, build and history. Plain Markdown + wikilinks; usable by any agent or human.

---

## 1. Before substantial development

Read these first (small files, load only what you need):

1. `knowledge/00 - Dashboard/Home.md` — vault navigation
2. `knowledge/00 - Dashboard/Project Status.md` — what is implemented right now
3. Then the domain doc you are about to touch:

| You are changing…       | Read first                                                              |
|-------------------------|-------------------------------------------------------------------------|
| DSP / signal flow       | `knowledge/02 - Architecture/Audio Signal Flow.md` + relevant note in `knowledge/03 - DSP Research/` |
| Parameters              | `knowledge/02 - Architecture/Parameter Architecture.md`                 |
| GUI / editor            | `knowledge/05 - UI and Design/UI Overview.md`                           |
| Threading / RT safety   | `knowledge/02 - Architecture/Threading and Real-Time Safety.md`         |
| Build / bundling        | `knowledge/07 - Build and Release/Build Guide.md`                       |
| Presets                 | `knowledge/05 - UI and Design/Preset System.md`                         |
| Anything architectural  | `knowledge/08 - Decisions/ADR Index.md`                                 |

**Git history:** recent work may be on unmerged, unpushed branches, so `main` can be behind.
Check `git branch -v` and `git log --oneline -20` for the current branch, and
`git log --oneline --graph --all` for everything. `git show <commit>` shows one change.

## 2. While working

- **Verify before trusting.** Vault docs are checked against source, but source always wins.
  If a doc contradicts `src/`, fix the doc and note it in
  `knowledge/04 - Development/Documentation Discrepancy Log.md`.
- **Update docs when implementation meaningfully changes** (new DSP stage, parameter added,
  signal flow changed, build command changed). Edit the affected note in place; keep it short.
- **Record architectural decisions** (framework choice, dependency change, RT-safety strategy)
  as a new ADR in `knowledge/08 - Decisions/` using the template
  `knowledge/99 - Templates/Architecture Decision Record.md`.
- **Maintain** `knowledge/00 - Dashboard/Project Status.md`,
  `knowledge/04 - Development/Known Bugs and Technical Debt.md` and
  `knowledge/04 - Development/Current Priorities.md` when reality changes.
- **Long tasks / context switches:** leave a handoff note in
  `knowledge/09 - AI Agent/Session Handoffs/` (filename `YYYY-MM-DD_HH-MM_Session-Handoff.md`;
  template: `knowledge/99 - Templates/Session Handoff.md`). Check that folder first when
  resuming a session.
- **Never overwrite established knowledge without re-checking it against the code first.**
  Mark anything you could not verify as `unverified`, and proposals as `proposal`
  (see `knowledge/09 - AI Agent/Vault Conventions.md`).

## 3. Hard constraints (do not violate)

- The real-time `process()` path must stay **allocation-free** and **lock-free**
  (no `Mutex`, no `Vec` growth, no `Box`, no `String` per sample/block).
- Audio→GUI data flows **only** through the `rtrb` ring buffer (`RingBuffer::new(8192)`)
  plus `AtomicF32`/param atomics. Never add locks shared with the audio thread.
- Plugin framework is **`nice-plug` 0.3** (an nih-plug *derivative* — verify API details in
  the crate itself, do not assume upstream nih-plug names). Editor is
  **`nice-plug-egui` 0.4 + `egui` 0.36** (there is **no Slint** in this repo anymore).
- Do not bump `nice-plug`, `nice-plug-egui`, `egui`, or transitive `baseview`/
  `raw-window-handle` versions without checking window/editor compatibility.
- Crate types stay `["cdylib", "rlib"]`; exports via `nice_export_clap!` + `nice_export_vst3!`
  (one cdylib serves both formats).
- Release profile keeps `lto = "thin"` + `strip = "symbols"`; `profiling` keeps debug info.
- Follow `nih-plug-build-inspired-export-instructions.md` at the repo root:
  **`cargo build` alone is not the deliverable** — finish with
  `cargo xtask bundle spectral_orgasm --release` and verify `target/bundled/` updated.

## 4. Stale files warning (verified 2026-11-10)

These repo files contain **outdated** information — do not treat them as truth:

- `README.md` — still describes Slint/plotters and old window sizes; build commands in it
  are mostly still valid, GUI section is not.
- `Spectral_Orgasm_MEMORY.md` — describes the old Slint stack (`slint`, `build.rs`,
  `assert_no_alloc`, `ringbuf`) that no longer exists in `Cargo.toml`.
- `PROMPT_FOR_NEXT_AGENT.md`, `gui_redesign2.md`, `src/spectral-orgasm-redesign-prompt.md` —
  historical task prompts (the preset bar they request already exists).
- `.cargo/config.toml` comment and `installer.iss` header — mention legacy
  `*_clap.dll` / `*_vst3.dll` artifact names; current build emits only `spectral_orgasm.dll`.

Details: `knowledge/04 - Development/Documentation Discrepancy Log.md`.

## 5. Quick reference

```shell
cargo xtask bundle spectral_orgasm --release   # build + bundle CLAP/VST3 into target/bundled/
cargo run --release --bin preview              # standalone GUI window, no DAW needed
cargo test                                     # unit tests (inline #[cfg(test)] modules)
cargo bench                                    # criterion DSP benchmarks
```

Do not change application code, dependencies, DSP behaviour or build configuration when your
task is documentation-only.

## 6. Archived builds (`relics/`)

`relics/` is a read-only historical record. Agents may read it to understand past progress, but
must never build from, copy from, install, modify or treat anything in it as current. All work
targets the current source tree and its latest bundle.

## 7. Module map

| Module | What it does |
|---|---|
| `src/lib.rs` | plugin shell: lifecycle, latency report, sample loop, analyzer feed |
| `src/snapshot.rs` (private) | block snapshot: the only mapping from parameters to DSP settings |
| `src/params.rs` | parameter declarations; `bands()` groups each band's parameters (low, mid, high) for the snapshot and editor |
| `src/dsp/` | DSP; imports neither `nice_plug` nor `params` |
| `src/gui/` | editor; `preset_bar.rs` only draws the preset strip, `desktop.rs` holds the OS file window |
| `src/presets/` | preset format, factory presets and the preset library (folder, list, selection); save/load walk the parameter list, so no per-parameter code |
| `src/spectrum.rs` | analyzer FFT on the GUI thread |

A new per-band parameter also goes into `BandParams` / `bands()` in `params.rs`.
A new parameter that affects audio goes into `params.rs`, `snapshot::read` and the wiring
table in `snapshot.rs` tests. Its reference files under `tests/` then need regenerating on
purpose. Full map: `knowledge/02 - Architecture/Codebase Architecture.md`.
