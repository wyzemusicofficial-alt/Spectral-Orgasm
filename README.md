# Spectral Orgasm

[![CI](https://github.com/wyzemusicofficial-alt/Spectral-Orgasm/actions/workflows/ci.yml/badge.svg)](https://github.com/wyzemusicofficial-alt/Spectral-Orgasm/actions/workflows/ci.yml)
[![License: GPL-3.0-only](https://img.shields.io/badge/license-GPL--3.0--only-blue.svg)](LICENSE)

**Spectral Orgasm** is a 3-band transient shaper audio plugin (VST3 + CLAP) written in
Rust. It is built with `nice-plug 0.3`, a native `nice-plug-egui 0.4` / `egui 0.36` editor,
and an integrated `realfft` spectrum analyzer.

## Features

- **3-band transient shaping** — Low/Mid/High bands split by an LR4 Linkwitz-Riley
  crossover with draggable crossover handles and a flat neutral band sum.
- **Per-band controls** — Attack, Sustain and Pump per band, plus dedicated band gain in
  the Envelope Shaping panel.
- **Envelope shaping** — global attack/release, slow/fast envelope multipliers, and
  curve control.
- **Web mode** — per-band feedback comb network with delay, feedback and mix controls.
- **Mixing and monitoring** — dry/wet mix, delta monitoring, per-band solo and bypass.
- **Output protection** — optional DC blocker, safety clip with hard or soft-knee modes,
  input/output gain.
- **Oversampling** — optional 2x / 4x oversampling with host latency reporting.
- **Stereo detection modes** — Independent, Linked and Mid/Side processing.
- **Editor** — live FFT spectrum analyzer, crossover response overlay, preset bar,
   resizable window with 50–200% GUI scale.
- **Presets** — `.sopreset` files (protobuf), factory presets, import and preset-folder access.
  JSON presets from earlier versions are converted automatically.
- **Single binary, both formats** — one `cdylib` exports both CLAP and VST3.

## Blood version

[`blood/`](blood) has the plugin written again in [Blood](https://github.com/anomalyco/blood) on
[bloodcurdling](https://github.com/AfkaraLP/bloodcurdling), with a new window that the graphics
card draws. It is a VST3 for Linux, macOS and Windows, and reads the same `.sopreset` folder. Hosts
see it as another plugin, so a session made with the Rust version keeps using that one.

With Blood 0.0.23 and [mise](https://mise.jdx.dev):

```shell
git submodule update --init
cd blood
mise trust && mise install
mise run install spectral_orgasm     # build it and put it where hosts look
mise run check spectral_orgasm       # typecheck, fuzz, test, draw and measure
mise run look spectral_orgasm out.png
mise run export spectral_orgasm      # one bundle for all three systems
blood bench                          # what a block of sound costs
```

Every push to `blood-port` renews the `blood-latest` release, and a `blood-v*` tag makes one of its own.

## Requirements

- [Rust](https://rustup.rs/) stable toolchain
- **Windows 10/11** — Visual Studio Build Tools with the C++ workload and Windows SDK
  (`x86_64-pc-windows-msvc`)
- **macOS CLAP build** — macOS with Xcode Command Line Tools (`lipo`)

## Building

From the repository root:

```shell
cargo xtask bundle spectral_orgasm --release
```

This builds the single cdylib and creates convenience bundles:

```text
target/release/spectral_orgasm.dll               # main cdylib (used for both formats)
target/bundled/Spectral Orgasm.clap              # copy of spectral_orgasm.dll
target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3
```

Equivalent invocations:

```shell
cargo xtask bundle --release          # crate name optional
```

Debug and profiling builds:

```shell
cargo xtask bundle --debug
cargo xtask bundle --profiling
```

### macOS CLAP

Windows builds are not loadable on macOS. On a Mac with Xcode Command Line Tools:

```shell
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo xtask bundle-macos --release
```

This creates a universal `target/mac_exports/Spectral Orgasm.clap` bundle. For one
architecture use `--arch arm64` or `--arch x86_64`. Copy the whole `.clap` directory to
`~/Library/Audio/Plug-Ins/CLAP/` and rescan plugins in your DAW.

Alternatively, run the **Build macOS CLAP** workflow from the repository's GitHub Actions
tab and download the `Spectral-Orgasm-macOS-CLAP` artifact.

## Installing

After building on Windows:

**VST3** — copy the bundle into the common VST3 folder:

```powershell
Copy-Item -Recurse -Force -LiteralPath "target/bundled/Spectral Orgasm.vst3" `
  -Destination "C:\Program Files\Common Files\VST3\"
```

**CLAP** — copy the `.clap` file into the common CLAP folder:

```powershell
Copy-Item -Force -LiteralPath "target/bundled/Spectral Orgasm.clap" `
  -Destination "C:\Program Files\Common Files\CLAP\"
```

These destinations require elevated PowerShell. After copying, rescan plugins in your DAW
(FL Studio, Ableton Live, REAPER, etc.).

## Development

```shell
cargo run --release --bin preview    # standalone editor window, no DAW needed
cargo test                           # unit and integration tests
cargo fmt --all -- --check           # formatting check
cargo clippy --all-targets -- -D warnings
cargo bench --no-run                 # compile DSP benchmarks
cargo bench                          # run DSP benchmarks
cargo doc --no-deps                  # API documentation
```

The real-time `process()` path must stay allocation-free and lock-free. Audio-to-GUI data
flows through a lock-free `rtrb` ring buffer and atomics.

## Project Layout

```text
├── .github/            CI workflows, issue templates and PR template
├── blood/              The version in Blood
├── benches/            Criterion DSP benchmarks
├── libs/               Patched third-party code (nice-plug 0.3)
├── resources/          Embedded fonts and factory presets
├── src/                Plugin source: DSP, GUI, parameters, presets, spectrum
│   └── bin/preview.rs  Standalone editor preview
├── tests/              Integration tests, golden data and fixtures
├── xtask/              Bundling automation
├── Cargo.toml          Crate manifest and build profiles
├── build.rs            Compiles the preset schema
└── LICENSE             GNU GPL v3.0
```

## License

Spectral Orgasm is licensed under **GPL-3.0-only**. See [LICENSE](LICENSE).

Author: J-HYE / Wyz3Music — <https://www.youtube.com/@wyzemusic_official>
