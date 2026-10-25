# Spectral Orgasm

3-band Transient Shaper with optional Web/Comb features — built with `nice-plug 0.3` + `Slint 1.16.1` (`slint-baseview 0.1`) + `plotters` spectrum (1216×220).

## Requirements

- [Rust](https://rustup.rs/) (stable, 1.70+)
- Windows 10/11 (VST3/CLAP targets `x86_64-win`)
- For installer: [Inno Setup 6](https://jrsoftware.org/isinfo.php)
- macOS export: macOS with Xcode Command Line Tools (including `lipo`)

## Building

After installing Rust, from the **crate root** (`spectral_orgasm/`):

```shell
cargo xtask bundle spectral_orgasm --release
```

This runs `cargo build --release` and creates convenience bundles (single `cdylib` exported as both formats):

```
target/release/spectral_orgasm.dll              # main cdylib (used for both CLAP and VST3)
target/bundled/Spectral Orgasm.clap             # copy of spectral_orgasm.dll
target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3
```

Alternative invocations (equivalent):

```shell
cargo xtask bundle --release          # crate name optional
cargo build --release                 # then manually copy spectral_orgasm.dll
```

Debug / profiling:

```shell
cargo xtask bundle --debug
cargo xtask bundle --profiling
```

## macOS CLAP

Windows builds are not loadable on Mac. To build locally, run these commands
on macOS. The default build creates a universal Apple Silicon + Intel CLAP
bundle in a separate directory, `target/mac_exports/Spectral Orgasm.clap`:

```shell
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo xtask bundle-macos --release
```

The `.clap` output is a macOS bundle directory containing `Contents/Info.plist`
and a universal executable. To build just one architecture, use
`cargo xtask bundle-macos --release --arch arm64` or
`cargo xtask bundle-macos --release --arch x86_64`. Copy the entire
`Spectral Orgasm.clap` directory to `~/Library/Audio/Plug-Ins/CLAP/`, then
rescan plugins in FL Studio.

Alternatively, run the **Build macOS CLAP** workflow from the repository's
GitHub Actions tab. Download and extract its `Spectral-Orgasm-macOS-CLAP`
artifact, then copy the included `.clap` bundle to the same plugin folder on
your Mac.

## Install (DAW scan)

**VST3** (default DAW scan path):
```powershell
Copy-Item -Recurse -Force -LiteralPath "target/bundled/Spectral Orgasm.vst3" -Destination "C:\Program Files\Common Files\VST3\"
# verifies: C:\Program Files\Common Files\VST3\Spectral Orgasm.vst3\Contents\x86_64-win\Spectral Orgasm.vst3
```

**CLAP**:
```powershell
Copy-Item -Force -LiteralPath "target/bundled/Spectral Orgasm.clap" -Destination "C:\Program Files\Common Files\CLAP\"
```

Requires elevated PowerShell for `C:\Program Files\...`. After copy, rescan plugins in your DAW (FL Studio / Ableton / Reaper).

## Verifying the Bundle

```powershell
Test-Path "target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3"  # True
Get-Item "target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3" | Select Length,LastWriteTime
Get-FileHash "target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3" -Algorithm SHA256
```

Expected layout on Windows:

```
target/bundled/Spectral Orgasm.vst3/
  Contents/x86_64-win/Spectral Orgasm.vst3  # 7-8 MB DLL
```

## Installer

`installer.iss` builds `installer_output/Spectral Orgasm Setup.exe` (Inno Setup). It expects `target\bundled\` artifacts; open in Inno Setup → Build → Compile.

## GUI

- Window: `1280x1080`, spectrum canvas `1216x220` (`src/gui.rs:21,31`)
- Slint `TouchArea` vertical drag = `egui::Sense::drag` equivalent; integrated FFT + crossover markers rendered in `src/gui.rs:283` (`render()`)
- Palette `ui/palette.slint`: Low `#00B4D8`, Mid `#9D4EDD`, High `#FF4D6D`

## DSP

See `src/dsp/chain.rs`, `src/params.rs` (per-band Attack/Sustain/Gain, crossovers at `low_freq`/`high_freq`).

## License

GPL-3.0-only — https://www.youtube.com/@wyzemusic_official
