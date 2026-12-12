---
title: Development Workflow
role: development
verification: verified
verified_on: 2026-11-10
sources: [README.md, nih-plug-build-inspired-export-instructions.md, xtask/src/main.rs, .cargo/config.toml, installer.iss]
---

# Development Workflow

The day-to-day loop for changing and validating this plugin. Consolidated from
`nih-plug-build-inspired-export-instructions.md` (repo-root rules — authoritative for
build discipline), the `xtask` code, and observed artifacts.

## Prerequisites

- Rust stable (installed toolchain on this machine: **1.99.1**; README claims 1.70+ —
  unverified).
- Windows: **MSVC C++ Build Tools + Windows SDK** (VS Build Tools/Community with the
  "Desktop development with C++" workload) — required by the default
  `x86_64-pc-windows-msvc` target. *(2026-11-10: the `VCTools` workload was installed on
  this machine's VS 2022 Community and `cargo test` runs green — verified.)*
- Optional: Inno Setup 6 (installer), Xcode CLT on macOS (macOS builds).

## The loop

```shell
# 1. Edit sources under src/  (pure Rust — no build.rs, no asset watching needed)

cargo test                          # 2. unit tests (inline #[cfg(test)] modules)
cargo xtask bundle spectral_orgasm --release   # 3. REAL deliverable: build + bundle
# 4. verify target/bundled/… is newer than the sources you touched
cargo run --release --bin preview   # 5. UI iteration without a DAW (GUI only)
cargo bench                         # 6. optional: DSP performance (criterion)
```

## Hard rules (from `nih-plug-build-inspired-export-instructions.md`, summarized)

1. **`cargo build`/`cargo check` is NOT the deliverable.** Compilation proves the crate
   builds, not that a loadable plugin exists. Finish with the bundle command.
2. **Verify the bundle updated** — `target/bundled/Spectral Orgasm.{clap,vst3}` timestamps
   must be newer than the edited sources; a stale/cached artifact means the step silently
   failed → stop and report, don't claim success.
3. **`cargo xtask --help` before assuming subcommands** — this project's xtask is custom
   (`bundle`, `bundle-macos`), not upstream nih-plug's `nih_plug_xtask`.
4. **If shipping to the user**, the installer must be rebuilt too
   (`installer.iss` → `installer_output/`, see [[Installer and Distribution]]) — bundling
   alone does not update `Setup.exe`. Always say which artifact you tested
   (bundled file vs installed).
5. Never report a GUI/DSP change "done" on compilation success alone.

## Validation options by change type

| Change | Minimum validation |
|---|---|
| DSP logic | `cargo test` + `cargo bench` sanity + listen via DAW or preview* |
| Params | `cargo test` (preset roundtrip covers ID/default drift) + host check |
| GUI | `cargo run --bin preview` + bundle + DAW check |
| Build/packaging | full bundle + timestamp check + installer build |

\* `preview` does **not** run the audio chain — for listening tests you must load the
bundled plugin in a DAW (see [[GUI Architecture]] → preview harness).

## Install for DAW testing (verified)

```powershell
# VST3
Copy-Item -Recurse -Force "target\bundled\Spectral Orgasm.vst3" -Destination "C:\Program Files\Common Files\VST3\"
# CLAP
Copy-Item -Force "target\bundled\Spectral Orgasm.clap" -Destination "C:\Program Files\Common Files\CLAP\"
```
Elevated PowerShell required; rescan plugins afterwards (FL Studio / Ableton / Reaper).

## Documentation loop (see [[Documentation Workflow]])

Meaningful implementation change → update the affected vault note → log discrepancies →
ADR for decisions → handoff note for long tasks.

## Environment quirks observed 2026-11-10

- No `git` binary available in the agent shell (repo has a `.git/` — history not
  inspectable from that environment).
- `cargo` not on the agent shell's PATH until Rust installed; full path
  `%USERPROFILE%\.cargo\bin\cargo.exe` worked.
- Leftovers from older pipelines exist (`target/release/standalone_ui.exe`,
  `spectral_orgasm_{clap,vst3}.dll`) — xtask prints them as "legacy, ignored".

## Related

[[Build Guide]] · [[Plugin Formats and Bundling]] · [[Testing Overview]] ·
[[Known Bugs and Technical Debt]] · [[ADR-0001 nice-plug Framework]]
