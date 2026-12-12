---
title: Build Guide
role: build
verification: verified
verified_on: 2026-11-10
sources: [README.md, xtask/src/main.rs, .cargo/config.toml, Cargo.toml, nih-plug-build-inspired-export-instructions.md]
---

# Build Guide

How to build Spectral Orgasm. Verified against `xtask`, `.cargo/config.toml` and
`Cargo.toml` on 2026-11-10. README build commands were re-checked and are correct in
their core (only its GUI/format commentary is stale — [[Documentation Discrepancy Log]]).

## Prerequisites

- Rust stable (MSVC toolchain on Windows): `rustup` from https://rustup.rs.
- **Windows:** VS Build Tools/Community **with the C++ workload + Windows SDK**
  (cargo needs `link.exe` + Windows SDK libs for `x86_64-pc-windows-msvc`).
- Optional: Inno Setup 6 (installer), macOS + Xcode CLT (macOS CLAP).
- Run all commands **from the crate root** (`spectral_orgasm/`).

## Primary command (verified)

```shell
cargo xtask bundle spectral_orgasm --release
```

`.cargo/config.toml` defines the alias: `xtask = run --manifest-path xtask/Cargo.toml --`.
The xtask (`xtask/src/main.rs`):

1. Runs `cargo build --release` in the project root.
2. Prints artifact status for `target/<profile>/spectral_orgasm.dll`
   (and *reports-if-present* the legacy `spectral_orgasm_{clap,vst3}.dll` as "legacy,
   ignored").
3. Creates the convenience bundle:
   - `target/bundled/Spectral Orgasm.clap` ← copy of `spectral_orgasm.dll`
   - `target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3` ← same copy
   (nice-plug 0.3 exports **both formats from the single cdylib** — see
   [[Plugin Formats and Bundling]]).

Crate name argument is optional (`cargo xtask bundle --release`); unknown names print a
warning but continue.

## Profiles (verified from `Cargo.toml`)

| Command | Profile | Result |
|---|---|---|
| `cargo xtask bundle spectral_orgasm --release` | `release` (`lto=thin`, `strip=symbols`) | shipping build |
| `cargo xtask bundle --debug` (default) | `debug` | fastest to compile, slow audio |
| `cargo xtask bundle --profiling` | `profiling` (= release + `debug=true`, `strip=none`) | symbols for profilers |
| `cargo build --release` alone | release | **compiles only** — no `target/bundled/` update |

⚠️ Default profile of `cargo xtask bundle` is **debug** — always pass `--release` for
shipping.

## Plain builds

`cargo build --release` produces `target/release/spectral_orgasm.dll`; you may install it
manually (copy to the CLAP/VST3 destinations — see [[Installer and Distribution]] paths),
but you won't get the `target/bundled/` structure.

## Validation (mandatory, from repo instructions)

After any `src/` change:
1. bundle succeeded (exit 0),
2. `target/bundled/…` files' **timestamps newer than the edited sources**,
3. never claim "done" from `cargo check`/`cargo build` alone.

## Dev loop extras

```shell
cargo test                      # unit tests
cargo bench                     # criterion DSP benches
cargo run --release --bin preview   # GUI window without DAW
cargo doc --no-deps             # nice-plug API docs (target/doc exists from past runs)
```

## Troubleshooting observed (2026-11-10)

| Symptom | Cause | Fix |
|---|---|---|
| `linker 'link.exe' not found` | VS C++ workload missing | install "Desktop development with C++" / `Microsoft.VisualStudio.Workload.VCTools` |
| VS installer exit **5007** | `--quiet`/`--passive` run non-elevated | re-run elevated from the start (UAC at launch) |
| VS installer exit **87** | bad CLI arg (e.g. `--wait` isn't supported by installer 4.11) | use `Start-Process … -Wait` instead of `--wait` |
| `cargo: command not found` (agent shells) | PATH not refreshed | use `%USERPROFILE%\.cargo\bin\cargo.exe` |

## Related

[[Plugin Formats and Bundling]] · [[Installer and Distribution]] · [[macOS CLAP Build]] ·
[[Development Workflow]] · [[Dependencies and Compatibility]]
