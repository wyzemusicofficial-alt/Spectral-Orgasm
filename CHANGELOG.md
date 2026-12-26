# Changelog

All notable changes to Spectral Orgasm are documented here.

## [Unreleased]

### Changed

- Presets are now `.sopreset` files (protobuf, `src/presets/preset.proto`) instead of `.json`.
  Existing JSON presets are converted when the preset folder is opened, and each original is
  kept as `.json.bak`. IMPORT still accepts `.json`. Earlier versions of the plugin cannot
  read `.sopreset` files.
- Preset saves go through a temporary file, so an interrupted save keeps the old file.
- Deleted factory presets, including Clean, now stay deleted. Delete `seeded-presets.txt` in
  the plugin's data folder to get them back.
- New Y2K-futurism editor with glass windows and rendered chrome and gel controls. Timing,
  In, Out and Mix are now knobs, the three folding sections are one tabbed panel, and the
  version moved from the footer to the header. Parameters, presets and sound are unchanged.

### Fixed

- Space and the DAW's shortcuts work again after clicking in the editor on Windows: the
  keyboard goes back to the host unless a text field is being typed into. Arrow-key control
  of knobs and sliders now only works in the standalone preview.
- Typing text such as `5€` for In or Out no longer panics, and `nan` is rejected.
- Crossover curves end at the bottom of the analyzer instead of running along it.
- Keyboard focus outlines on toggles and selectors are no longer clipped out of sight.

### Added

- A rescan button in the preset strip, to re-read the folder after files change outside the
  plugin.
- Every value box, including the two crossover labels, takes typed input: click, type, Enter
  or click away to apply, Esc to cancel.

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
