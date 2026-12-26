# Changelog

All notable changes to Spectral Orgasm are documented here.

## [Unreleased]

## [0.1.0] - 2026-12-26

### Added

- 3-band transient shaper plugin for VST3 and CLAP from a single Rust `cdylib`
- LR4 Linkwitz-Riley crossover with draggable crossover handles and flat neutral sum
- Per-band Attack, Sustain, Pump and gain controls
- Global envelope shaping and per-band fast/slow multipliers
- Web mode per-band feedback comb network with delay, feedback and mix controls
- Dry/wet mix, delta monitoring, per-band solo and bypass
- Optional DC blocker and safety clip with hard/soft-knee modes
- Optional 2x/4x oversampling with latency reporting
- Independent, Linked and Mid/Side stereo detection modes
- Live FFT spectrum analyzer with crossover response overlay
- Native egui editor with 50–200% GUI scaling and resizable window
- JSON preset format, factory presets, preset import and folder access
- Standalone editor preview binary (`cargo run --release --bin preview`)
- Windows and macOS CLAP bundling via `cargo xtask`
- CI workflow for formatting, building, testing and linting
