---
title: Plugin Formats and Bundling
role: build
verification: verified
verified_on: 2026-11-10
sources: [src/lib.rs, xtask/src/main.rs, target/bundled/, .cargo/config.toml]
---

# Plugin Formats and Bundling

How one Rust cdylib becomes installable CLAP **and** VST3 plugins (verified 2026-11-10).

## Export mechanism (verified from `src/lib.rs`)

```rust
nice_export_clap!(SpectralOrgasm);   // CLAP_ID: com.wyz3music.spectral-orgasm
nice_export_vst3!(SpectralOrgasm);   // VST3_CLASS_ID: b"SpecOrgasmPlugin"
crate-type = ["cdylib", "rlib"]
```

- **Single artifact:** `target/<profile>/spectral_orgasm.dll` contains **both** plugin
  entry points (nice-plug 0.3 behaviour). The `.rlib` exists only so benches/preview bin
  can link the code.
- Metadata used by hosts: name "Spectral Orgasm", vendor "Wyz3Music", version from
  `CARGO_PKG_VERSION` (0.1.0), CLAP features `AudioEffect/Stereo/Mono`,
  VST3 subcategory `Fx`.
- The I/O layout offers hosts **stereo 2→2 and mono 1→1** (host picks per instance).

## Bundle layout produced by `cargo xtask bundle --release` (verified in `xtask`)

```
target/bundled/
├── Spectral Orgasm.clap                       ← plain copy of spectral_orgasm.dll (Windows CLAP is a file)
└── Spectral Orgasm.vst3/
    └── Contents/x86_64-win/Spectral Orgasm.vst3   ← same copy, VST3 bundle layout
```

Both destinations get the **identical DLL bytes** — format detection is done by the
host probing exported entry points, not by file content differences.

## Legacy artifacts (do not use)

`target/release/spectral_orgasm_clap.dll` and `spectral_orgasm_vst3.dll` come from an
older two-DLL pipeline (they still exist in this repo's `target/`). The current xtask
explicitly labels them *"legacy, ignored — bundling from spectral_orgasm.dll"*. Stale
docs referencing them: `.cargo/config.toml` comment, `installer.iss` header comment
([[Documentation Discrepancy Log]] rows 7–8).

## Install destinations (verified, Windows)

| Format | Destination | Notes |
|---|---|---|
| CLAP | `C:\Program Files\Common Files\CLAP\Spectral Orgasm.clap` (file) | |
| VST3 | `C:\Program Files\Common Files\VST3\Spectral Orgasm.vst3\Contents\x86_64-win\Spectral Orgasm.vst3` (file inside bundle dir) | README documents this exact tree |

Elevated copy + DAW rescan required (FL Studio / Ableton / Reaper per README).

Verification snippet (from README, still valid):

```powershell
Test-Path "target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3"  # True
Get-FileHash "target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3" -Algorithm SHA256
```

## Framework caveat

`nice-plug` is an nih-plug **derivative**, not upstream nih-plug: bundling conventions
look similar (e.g. `target/bundled/`, bundle subcommands) but *always* confirm against
this repo's `xtask/src/main.rs` — no `bundler.toml` exists here (the nih-plug-style
metadata lookup described in `nih-plug-build-inspired-export-instructions.md` is
approximated by hardcoded names in the xtask). See [[ADR-0001 nice-plug Framework]].

## Related

[[Build Guide]] · [[Installer and Distribution]] · [[macOS CLAP Build]] ·
[[ADR-0005 Single cdylib for CLAP and VST3]]
