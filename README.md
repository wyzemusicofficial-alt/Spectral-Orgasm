# Spectral Orgasm

3-band Transient Shaper with optional Web/Comb features — built with `nice-plug 0.3`, a native `nice-plug-egui 0.4` / `egui 0.36` editor, and an integrated `realfft` spectrum analyzer.

## Requirements

- [Rust](https://rustup.rs/) (stable; CI uses the current stable toolchain)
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

- Native egui editor; logical size `1180x820` (`BASE_WIDTH` / `BASE_HEIGHT` in `src/gui/mod.rs`).
- Layout lives in `src/gui/mod.rs`, the FFT + crossover plot and drag handles in
  `src/gui/analyzer.rs`, and reusable knobs/toggles in `src/gui/widgets.rs`.
- Spectrum analysis runs on the GUI thread (`src/spectrum.rs`), fed by the lock-free
  `rtrb` ring buffer; the audio thread never runs FFT or rendering.
- Palette (`src/gui/theme.rs`): Low `#38BDF8`, Mid `#C084FC`, High `#F87171`.
- `cargo run --release --bin preview` opens the editor in a standalone window without a DAW.

## DSP

See `src/dsp/chain.rs`, `src/params.rs` (per-band Attack/Sustain/Gain/Pump, crossovers at `low_freq`/`high_freq`).

## License

GPL-3.0-only — https://www.youtube.com/@wyzemusic_official
