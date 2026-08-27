# Build & Export Instructions — nice-plug bundling

**This project's plugin framework is `nice-plug` (crate `nice_plug_core`).**
It is a fork/derivative of `nih-plug` (https://github.com/robbert-vdh/nih-plug)
and follows the same overall architecture and bundling conventions, but it is
a distinct codebase — do not assume every nih-plug detail (subcommand names,
macro names, crate names) carries over unchanged. Where this file references
nih-plug conventions below, treat them as "verify this against `nice_plug_core`
first," not as guaranteed facts about this project.

Follow these rules for **every** task that touches plugin source, DSP code,
or the `.slint` GUI files — not just when explicitly asked to "build" or
"export."

## 1. `cargo build` is not the deliverable

`cargo build` / `cargo check` only compile the crate. They do **not**
produce a loadable `.vst3` or `.clap` plugin bundle. If a task changes
anything under `src/`, `ui/`, or `build.rs`, do not consider the task done
until the plugin has actually been re-bundled (step 3).

## 2. Confirm source-file watching before rebuilding

This project has **no `build.rs`** and **no `.slint`/asset files** — the
editor is built with native `egui` (nice-plug-egui), so all GUI source lives
under `src/` as `.rs`. Cargo automatically recompiles when any `.rs` file
changes; there are no non-`.rs` assets that need `rerun-if-changed` entries.

## 3. Always finish with the project's bundle/export command — verify it first

Before running anything, inspect the `xtask` crate in this repo (e.g.
`xtask/src/main.rs` and its `Cargo.toml`) or run `cargo xtask --help` to
find the actual bundling subcommand `nice_plug_core` provides. Do not assume
it's identical to upstream nih-plug's `nih_plug_xtask` — confirm the
subcommand and flag names in this codebase first.

In upstream `nih-plug`, the equivalent command is:
```
cargo xtask bundle <package_name> --release
```
Use this as your starting guess only, then correct it against what's
actually in `nice_plug_core`/this project's `xtask` crate. Whatever the
confirmed command is, it should:
- Detect which plugin formats the crate exports (VST3/CLAP export macros —
  check `nice_plug_core`'s naming, e.g. it may still be
  `nih_export_vst3!`/`nih_export_clap!` or renamed)
- Read plugin name/vendor/version metadata from `bundler.toml`
- Copy the compiled binary plus resources into the correct bundle
  structure under `target/bundled/`

If the bundle command fails or can't be found, stop and report this rather
than silently falling back to plain `cargo build` and calling the task done.

## 4. Verify the bundle actually updated

After bundling, check that the output in `target/bundled/<plugin>.vst3`
(and `.clap` if applicable) has a modification time **newer** than the
source files just edited. If it doesn't, the bundle step silently failed or
picked up a cached artifact — stop and report this rather than assuming
success.

## 5. Installer / distributable builds

If the task is preparing something for the user to actually test or ship
(not just verifying compilation), also re-run the packaging step that
produces `installer_output/Spectral Orgasm Setup.exe` (the Inno Setup
script at `installer.iss`). Re-bundling alone does not update this file —
it only reflects whatever was bundled at the time the installer was last
built. Confirm with the user which target they're testing against
(raw bundled `.vst3`/`.clap` vs. the installed build via `Setup.exe`) if
it's ambiguous.

## 6. Never report "done" based on compilation success alone

A successful `cargo build`/`cargo check` output is not evidence the plugin
was updated in any DAW-testable way. Only report a GUI/DSP change as
complete once:
- The crate compiles
- The project's actual bundle command (verified per step 3, not assumed
  from nih-plug) has been run and succeeded
- The bundled output's timestamp reflects the new build
- (If relevant) the installer has been rebuilt and the user knows which
  artifact to test
