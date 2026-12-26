# Build & Export Guide

Spectral Orgasm uses **nice-plug 0.3** (a fork/derivative of nih-plug) together with
`xtask` for bundling. `cargo build` alone compiles the crate but does not produce a
DAW-ready plugin bundle.

## 1. `cargo build` is not the deliverable

`cargo build` / `cargo check` only compile the crate. For anything that changes plugin
source or DSP code, finish with the project's bundle command and verify the output.

The editor is native `egui` (`nice-plug-egui`), so all GUI source lives under `src/`, with
its embedded fonts in `src/gui/fonts/`. The build script, `src/build.rs`, compiles the preset
schema `src/presets/preset.proto`.

## 2. Bundle commands

Run commands from the repository root (`spectral_orgasm/`).

### Windows (VST3 + CLAP)

```shell
cargo xtask bundle spectral_orgasm --release
```

The crate name is optional: `cargo xtask bundle --release` is equivalent.

This runs `cargo build --release` and creates convenience bundles under
`target/bundled/`:

```text
target/bundled/
├── Spectral Orgasm.clap                         # copy of spectral_orgasm.dll
└── Spectral Orgasm.vst3/
    └── Contents/x86_64-win/Spectral Orgasm.vst3  # same DLL bytes
```

nice-plug 0.3 exports both formats from the single cdylib
(`target/release/spectral_orgasm.dll`).

### macOS (CLAP)

Run on macOS with Xcode Command Line Tools installed:

```shell
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo xtask bundle-macos --release
```

This produces `target/mac_exports/Spectral Orgasm.clap` (universal bundle by default).
Use `--arch arm64` or `--arch x86_64` for a single architecture.

### Profiles

| Command | Profile | Use |
|---|---|---|
| `cargo xtask bundle spectral_orgasm --release` | `release` (`lto = "thin"`, `strip = "symbols"`) | Shipping build |
| `cargo xtask bundle --debug` (default) | `debug` | Fast compile, slow audio |
| `cargo xtask bundle --profiling` | `profiling` (`release` + debug symbols, unstripped) | Profilers |

## 3. Verify the bundle updated

After bundling, confirm the bundle output timestamp is newer than the source files you
edited. If it is not, stop and report the problem instead of assuming success:

```powershell
Get-Item "target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3" |
  Select-Object Length, LastWriteTime
```

## 4. Distribution

There is no Inno Setup installer script tracked in this repository. The distributable
Windows artifacts are the bundles in `target/bundled/`; macOS CLAP builds are created by
`cargo xtask bundle-macos` or the **Build macOS CLAP** GitHub Actions workflow.

## 5. Never report "done" from compilation alone

A successful `cargo build` / `cargo check` is not evidence that the plugin was updated in
a DAW-testable way. Only report a GUI/DSP change complete once:

- The crate compiles and tests pass
- The bundle command above succeeds
- The bundled output reflects the new build
