---
title: ADR-0005 Single cdylib for CLAP and VST3
type: adr
status: accepted
date: inferred
verification: verified
verified_on: 2026-11-10
sources: [Cargo.toml, src/lib.rs, xtask/src/main.rs, installer.iss]
---

# ADR-0005: One `cdylib` exports both CLAP and VST3

## Context

nice-plug 0.3 (this crate's framework) exports multiple plugin formats from a single
shared library, unlike older pipelines that emitted per-format DLLs (legacy
`spectral_orgasm_clap.dll` / `spectral_orgasm_vst3.dll` artifacts still linger in
`target/` from that era).

## Decision (verified in code)

- `crate-type = ["cdylib", "rlib"]`; macros:
  `nice_export_clap!(SpectralOrgasm);` + `nice_export_vst3!(SpectralOrgasm);` in
  `src/lib.rs`.
- One artifact `target/<profile>/spectral_orgasm.dll` is copied by the xtask to **both**
  bundle destinations (`Spectral Orgasm.clap` and `…/x86_64-win/Spectral Orgasm.vst3`),
  and by `installer.iss` to **both** install paths — same bytes, host probes entry points.
- The `.rlib` exists for `benches/` and `bin/preview` linkage only.

## Consequences

- ✅ Build/bundle/install pipelines are trivial: one compile, two copies — half the
  artifact management, formats can't drift apart.
- ✅ CI/artifact size simpler (one binary to sign/upload per platform).
- ⚠️ A regression in either export macro breaks **both formats simultaneously** —
  release testing must cover a VST3 host *and* a CLAP host ([[Installer and Distribution]]
  checklist).
- ⚠️ Stale references to the old two-DLL layout persist in `.cargo/config.toml` and
  `installer.iss` comments (discrepancy log #7/#8); xtask self-documents them as
  "legacy, ignored".

## Alternatives considered

- Per-format DLLs (previous pipeline): more moving parts, format skew risk; explicitly
  retired by the xtask's legacy handling.

## Related

[[Plugin Formats and Bundling]] · [[Build Guide]] · [[ADR-0001 nice-plug Framework]] ·
[[macOS CLAP Build]] (dylib → `.clap` bundle is the macOS analogue)
