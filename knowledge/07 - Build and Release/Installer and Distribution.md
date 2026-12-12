---
title: Installer and Distribution
role: build
verification: verified
verified_on: 2026-11-10
sources: [installer.iss, installer_output/, README.md]
---

# Installer and Distribution

Windows installer pipeline (verified against `installer.iss` 2026-11-10).

## The script (`installer.iss`, Inno Setup 6)

| Setting | Value (verified) |
|---|---|
| App name / version | Spectral Orgasm / 0.1.0 (hardcoded `#define MyAppVersion`) |
| Publisher / URL | Wyz3Music / YouTube homepage |
| AppId GUID | `{8F3C2A1E-5D7B-4E9F-A6C8-1B2D3E4F5A6B}` (stable across upgrades) |
| Output | `installer_output/Spectral Orgasm Setup.exe` (lzma2, solid) |
| Privileges | admin (`PrivilegesRequired=admin`) |
| Components | `clap` and/or `vst3` (default "full" installs both; at least one enforced by Pascal `NextButtonClick`) |
| Icon | Inno's built-in classic icon (`compiler:SetupClassicIcon.ico`) |
| Uninstall | removes `…\VST3\Spectral Orgasm.vst3` tree (`UninstallDelete`) |

**Files section (verified — important):** both components source **`target\release\spectral_orgasm.dll`**
directly:
- → `{commonpf}\Common Files\CLAP\Spectral Orgasm.clap`
- → `{commonpf}\Common Files\VST3\Spectral Orgasm.vst3\Contents\x86_64-win\Spectral Orgasm.vst3`

⚠️ So the installer consumes **`cargo build --release` output**, *not* `target/bundled/`
(README claims "expects `target\bundled\`" — wrong; logged as discrepancy #9). The xtask's
post-build note also says "currently expects spectral_orgasm.dll".

## Build procedure (verified)

1. `cargo xtask bundle spectral_orgasm --release` (or at minimum `cargo build --release`)
   — ensures `target\release\spectral_orgasm.dll` is fresh.
2. Open `installer.iss` in **Inno Setup Compiler** → Build → Compile.
3. Output appears in `installer_output/Spectral Orgasm Setup.exe` (repo also carries a
   `.zip` of it).
4. The installer only reflects what existed at **compile time** — after any plugin change,
   redo step 2 (repo instruction §5: bundling alone does *not* update the Setup.exe).

## Version sync caveat (verified)

`MyAppVersion` in `installer.iss` is **manually hardcoded "0.1.0"** — it does not read
`Cargo.toml`. Same for the macOS `Info.plist` version in the xtask. Bumping the crate
version requires touching these too (debt candidate).

## Shipped-state evidence (derived)

`installer_output/Spectral Orgasm Setup.exe` + `.zip` exist with real sizes → an installer
has been produced before. `Previous Working build of the vst plugin/` holds a known-good
`.vst3` (manual backup, outside the pipeline).

## Distribution checklist (proposal)

- [ ] `cargo test` green
- [ ] release bundle fresh (timestamp check)
- [ ] installer rebuilt + version bumped in `installer.iss`
- [ ] manual smoke test in ≥1 DAW (VST3) + ≥1 CLAP host
- [ ] SHA256 recorded; zip uploaded for release
- [ ] macOS CLAP built separately ([[macOS CLAP Build]]) — not covered by this installer

## Related

[[Build Guide]] · [[Plugin Formats and Bundling]] · [[Development Workflow]] ·
[[macOS CLAP Build]]
