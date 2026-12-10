# MEMORY.md — Persistent Project Memory (nih-plug workspace)

> Loaded automatically as core context. Keep concise; update when build constraints change.

## Workspace layout
- `nih_plug template/` — minimal ResoVoid template (truce 6.3 + truce-slint, no Slint UI deps yet).
- `ResoVoid (Project Bootleg Soothe2)/` — dynamic resonance suppressor (Soothe2-inspired). Full UI, spectrum-analyzer, ringbuf.
- `spectral_orgasm/` — effect plugin on `nice-plug 0.3` + native `nice-plug-egui 0.4` / `egui 0.36` (no Slint); bench/installer retained, `truce.toml` removed.

## Core build constraints
- **Framework:** `spectral_orgasm` on `nice-plug 0.3` + `nice-plug-egui 0.4` + `egui 0.36` (default features); one cdylib exports both CLAP and VST3 via `nice_export_clap!` / `nice_export_vst3!`. `ResoVoid`/`template` are separate truce projects outside this crate.
- **Crate types:** `cdylib` + `rlib` in all plugins.
- **Rust edition:** 2021 everywhere.
- **Editor:** native egui (`src/gui/`), no Slint and no `build.rs`. Layout in `src/gui/mod.rs`, analyzer in `src/gui/analyzer.rs`, theme in `src/gui/theme.rs`.
- **Real-time audio rules:** the `process()` path must stay allocation-free and lock-free. Audio→GUI data uses `rtrb 0.3.3` (8192-sample ring); parameters use atomics. `tests/rt_alloc.rs` enforces this for the DSP chain with a counting allocator.
- **DSP crates in use:** `realfft 3.5` + `num-complex 0.4` for the GUI-thread spectrum; `serde`/`serde_json` + `rfd`/`directories` for presets.
- **Profiles:** release uses `lto = "thin"` + `strip = "symbols"`; a `profiling` profile inherits release but keeps debug info (`strip = "none"`).
- **Benchmarks:** criterion `0.8.2` under `benches/`; baseline in `docs/bench_baseline.md`.

## Build commands
- `spectral_orgasm` (nice-plug): `cargo xtask bundle spectral_orgasm --release` builds `target/release/spectral_orgasm.dll` and writes
  `target/bundled/Spectral Orgasm.clap` plus `target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3`.
  Standalone editor preview: `cargo run --release --bin preview`.
- `ResoVoid`/`template` (truce): `cargo xtask bundle <crate>` or plain `cargo build --release`.
- Windows installer for spectral_orgasm: `installer.iss` (Inno Setup, expects `target/bundled/`), output in `installer_output/`.

## Conventions
- Author: Wyz3Music; license GPL-3.0 (only/or-later per crate — check Cargo.toml before redistributing).
- Each subdirectory is its own independent cargo project with its own lockfile/target — run cargo commands from within the specific crate directory.
