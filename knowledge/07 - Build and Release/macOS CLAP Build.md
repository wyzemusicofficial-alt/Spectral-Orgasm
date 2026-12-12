---
title: macOS CLAP Build
role: build
verification: verified
verified_on: 2026-11-10
sources: [xtask/src/main.rs, README.md, .github/workflows/build-macos.yml]
---

# macOS CLAP Build

macOS produces **CLAP only** in this project (no macOS VST3 path exists). Verified
against `xtask` and the CI workflow 2026-11-10.

## Local build (must run on macOS)

```shell
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo xtask bundle-macos --release                # universal binary (default)
cargo xtask bundle-macos --release --arch arm64   # Apple Silicon only
cargo xtask bundle-macos --release --arch x86_64  # Intel only
```

Verified `bundle-macos` behaviour (`xtask/src/main.rs`):
1. **Hard-refuses to run on non-macOS** (exit 1 with message — needs Xcode CLT incl. `lipo`).
2. `cargo build --target <t> [--release|--profile profiling]` per architecture.
3. Expects `target/<target>/<profile>/libspectral_orgasm.dylib` per arch.
4. Output: `target/mac_exports/Spectral Orgasm.clap` — a real **bundle directory**:
   ```
   Spectral Orgasm.clap/
   ├── Contents/Info.plist        ← generated (CFBundleExecutable "Spectral Orgasm",
   │                                id com.wyz3music.spectral-orgasm, version 0.1.0)
   └── Contents/MacOS/Spectral Orgasm   ← lipo -create of both dylibs (universal)
   ```
   Single-arch runs copy the one dylib instead of `lipo`.
5. `--profiling`/`--debug` also supported (profile dir logic mirrors `bundle`).

Install: copy the whole `.clap` directory to `~/Library/Audio/Plug-Ins/CLAP/`, rescan in
FL Studio (README).

## CI build (verified `.github/workflows/build-macos.yml`)

- Name: "Build macOS CLAP" — **`workflow_dispatch` only** (manual trigger; no
  push/PR automation).
- Runner `macos-14`; adds both Rust targets; runs `cargo xtask bundle-macos --release`;
  zips via `ditto -c -k --sequesterRsrc --keepParent`;
  uploads artifact `Spectral-Orgasm-macOS-CLAP` (14-day retention, fails if missing).
- `permissions: contents: read` only.

User flow: GitHub repo → Actions tab → run workflow → download artifact → extract → copy
`.clap` to the plugin folder.

## Verified constraints / caveats

- **Windows-built DLLs are not loadable on Mac** (README) — macOS builds must originate
  from macOS hardware or this workflow; there is no cross-compile-from-Windows path.
- The plist version (`0.1.0`) and the installer version are **hardcoded** — bump all three
  (Cargo.toml, xtask plist, installer.iss) together when releasing
  (see [[Installer and Distribution]] version caveat).
- No VST3 export is wired for macOS here — `nice_export_vst3!` exists in code, but the
  macOS bundler only assembles a `.clap`. Whether a VST3 bundle could be produced by
  copying the dylib into a `Contents/<arch>/` tree is **untested** (proposal only).
- CI was **not exercised** in this session (manual-dispatch workflow; no run evidence
  in-repo beyond `target/mac_exports/downloaded/Spectral-Orgasm-macOS-CLAP.zip` present
  locally → a previous artifact was downloaded at some point (derived)).

## Related

[[Build Guide]] · [[Plugin Formats and Bundling]] · [[Installer and Distribution]] ·
[[Dependencies and Compatibility]]
