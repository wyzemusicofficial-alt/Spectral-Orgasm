# relics — archived Spectral Orgasm builds

**`relics/` is a read-only historical record. Do not build from, copy from, install, modify, or
treat anything in this directory as current.** All work targets the current source tree and its
latest bundle (`target/bundled/`).

All timestamps below are UTC unless noted. Paths are relative to the repository root unless
absolute. Archived binaries are ignored by Git (`.gitignore` keeps only this `README.md`).

## Current build (kept outside `relics/`)

- `target/bundled/Spectral Orgasm.clap`
- `target/bundled/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3`
- `target/release/spectral_orgasm.dll`
- Size `7,794,688` B each · mtime `2026-12-22T04:47:27Z` ·
  SHA-256 `76EC534B8C77BC2623B1DE423D46B87AC9D65BB01EA0757DFF1FE88B57BD388F`
- Source: `4f425f5` (Phase 8 global envelope shaping), golden tests added in HEAD `35a47be`.

---

## `2026-10-25_unknown` — commit unknown

No build record ties these binaries to a git commit.

| Item | Details |
|---|---|
| Archived path | `relics/2026-10-25_unknown/Spectral Orgasm.vst3` |
| Original path | `Previous Working build of the vst plugin\Spectral Orgasm.vst3` (folder removed after move) |
| Date | `2026-10-25T11:37:05Z` (2026-10-25 22:37 local) |
| Size | `7,253,504` B |
| SHA-256 | `C5877CF6FD0153EBCDDD84A9B289CFA9E05A5FD86935C52DF366ECB28688E8DD` |
| Known | Flat VST3 binary (not a `.vst3` bundle); pre-Phase-8 (no `safety_clip`, `env_time_scale` or `env_curve` strings); commit unknown. Do not use. |

| Item | Details |
|---|---|
| Archived path | `relics/2026-10-25_unknown/Downloads_spectral_orgasm.vst3/Spectral Orgasm.vst3` |
| Original path | `C:\Users\AnonGamer1\Downloads\spectral_orgasm.vst3\Spectral Orgasm.vst3` |
| Date | `2026-10-25T11:37:05Z` |
| Size | `7,253,504` B |
| SHA-256 | `C5877CF6FD0153EBCDDD84A9B289CFA9E05A5FD86935C52DF366ECB28688E8DD` |
| Known | Byte-identical duplicate of the “Previous Working build” binary above; commit unknown. Do not use. |

---

## `2026-12-14_bf106b5` — commit `bf106b5`

Evidence: `BUILD.txt` shipped inside the extracted folder and zip names commit `bf106b5`
(branch `gui-neon`); that commit exists in git history (`bf106b5`, 2026-12-14,
`docs(hardening): mark handoff complete`).

| Archived path | Original path | Date (UTC) | Size (B) | SHA-256 |
|---|---|---|---:|---|
| `relics/2026-12-14_bf106b5/Spectral Orgasm 0.1.0-win64-bf106b5-2026-12-14_232417/Spectral Orgasm.clap` | `dist\Spectral Orgasm 0.1.0-win64-bf106b5-2026-12-14_232417\Spectral Orgasm.clap` | 2026-12-14T12:03:16Z | 7,693,312 | `17486E1C2E62A2E819016A9232BDBB98CD1C606618AF7141A8E6BBB94584C3C4` |
| `relics/2026-12-14_bf106b5/Spectral Orgasm 0.1.0-win64-bf106b5-2026-12-14_232417/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3` | `dist\Spectral Orgasm 0.1.0-win64-bf106b5-2026-12-14_232417\Spectral Orgasm.vst3\Contents\x86_64-win\Spectral Orgasm.vst3` | 2026-12-14T12:03:16Z | 7,693,312 | `17486E1C2E62A2E819016A9232BDBB98CD1C606618AF7141A8E6BBB94584C3C4` |
| `relics/2026-12-14_bf106b5/Spectral Orgasm 0.1.0-win64-bf106b5-2026-12-14_232417.zip` | `dist\Spectral Orgasm 0.1.0-win64-bf106b5-2026-12-14_232417.zip` | 2026-12-14T12:24:17Z | 6,855,107 | `ACD0DDBF80FADB57277C1AC5AE8BECC1C46582609306F47B4BBD743C2AF3CF59` |

Also in the extracted folder: `BUILD.txt` (569 B). The zip contains the same CLAP/VST3 binaries
and `BUILD.txt`.

Known version (from `BUILD.txt`): Spectral Orgasm 0.1.0 win64, built 2026-12-14, commit
`bf106b5`, CLAP + VST3; `cargo test` 35 passed / 0 failed / 2 ignored; clap-validator 0.4.1
33 success / 0 failed / 0 warnings / 11 skipped; benchmarks full stereo 452.5 ns, web 472.1 ns
(pre-hardening 481.7 / 496.6 ns). Old — do not use.

---

## `2026-12-20_d5b93f8` — commit `d5b93f8`

Evidence: `BUILD.txt` inside the extracted folder and zip names commit `d5b93f8` (branch
`gui-neon`, source code at `8345f60`); `d5b93f8` exists in git history (2026-12-19,
`docs: record FL Studio manual release-gate pass`).

| Archived path | Original path | Date (UTC) | Size (B) | SHA-256 |
|---|---|---|---:|---|
| `relics/2026-12-20_d5b93f8/Spectral Orgasm 0.1.0-win64-d5b93f8-2026-12-20_000335/Spectral Orgasm.vst3/Contents/x86_64-win/Spectral Orgasm.vst3` | `dist\Spectral Orgasm 0.1.0-win64-d5b93f8-2026-12-20_000335\Spectral Orgasm.vst3\Contents\x86_64-win\Spectral Orgasm.vst3` | 2026-12-19T12:15:39Z | 7,743,488 | `0C95BB0DF34EDECA12E7A47255936A22D2D481DEDC1F94E6BA9D8B50C8B1ADCD` |
| `relics/2026-12-20_d5b93f8/Spectral Orgasm 0.1.0-win64-d5b93f8-2026-12-20_000335.zip` | `dist\Spectral Orgasm 0.1.0-win64-d5b93f8-2026-12-20_000335.zip` | 2026-12-19T13:03:35Z | 3,444,014 | `BB05706F5BF3226730F91339EB4094274CFF077305F272E85273109D7FD79C10` |

Also in the extracted folder: `BUILD.txt` (461 B). The zip contains the same VST3 binary
(bundle timestamp `2026-12-19T12:15:39Z`) and `BUILD.txt`.

Known version (from `BUILD.txt`): Spectral Orgasm 0.1.0 win64, VST3 only, built 2026-12-20
(bundle `2026-12-19T12:15:39Z`), commit `d5b93f8`, source at `8345f60`; `cargo test` 77 passed /
0 failed / 3 ignored; benchmarks full stereo 324.65 ns, web 346.19 ns, chain 129.70 ns (Phase 0).
Old — do not use.

---

## `2026-12-20_6b86cb7` — commit `6b86cb7` (hash + build-record evidence)

Evidence tying this build to `6b86cb7`:

- `MANUAL_TESTS.md` (“Current-bundle state (2026-12-20 22:32)”) records that at HEAD `6b86cb7`
  the 2026-12-20 22:32:14 local build produced `target/release/spectral_orgasm.dll`,
  `target/bundled/Spectral Orgasm.clap` and the VST3 binary at 7,775,232 B with SHA-256
  `1B1ED22F2BB91317E44064F39F56C9D8D3A3954757AE04D790754E6790E1F781`; `cargo test` 77 passed /
  0 failed / 3 ignored; owner manual FL Studio 26 VST3 + CLAP pass including preset import.
- `MANUAL_TESTS.md` (“Installer rebuild (2026-12-20)”) records that `installer.iss` was compiled
  with Inno Setup ISCC against that exact DLL (`1B1ED22F…`, 7,775,232 B, 22:32:14 local) and
  produced `installer_output/Spectral Orgasm Setup.exe` (4,237,070 B, 2026-12-20 23:05:38 local)
  and `Spectral Orgasm Setup.zip` (3,757,421 B, 23:05:53 local). The installer payload itself is
  LZMA2-compressed and was not independently extracted; the tie is the recorded ISCC input DLL
  hash + build record.
- The archived installed copies below hash to `1B1ED22F…` byte-for-byte, matching that recorded
  `6b86cb7` DLL. Git history places `6b86cb7` (2026-12-20 22:33:39 +1100,
  `refactor(dsp): pair per-band values/state and share sample finalization`) as HEAD when the
  installer was compiled (next commit `549d773` at 23:20:05 +1100); timestamps alone are not
  relied on.

| Archived path | Original path | Date (UTC) | Size (B) | SHA-256 |
|---|---|---|---:|---|
| `relics/2026-12-20_6b86cb7/Spectral Orgasm Setup.exe` | `installer_output\Spectral Orgasm Setup.exe` | 2026-12-20T12:05:38Z | 4,237,070 | `2B2481B997A9BF7FD5E7C17E230CACE2A8FB48855BB3C888A1F284415CF140FB` |
| `relics/2026-12-20_6b86cb7/Spectral Orgasm Setup.zip` | `installer_output\Spectral Orgasm Setup.zip` | 2026-12-20T12:05:53Z | 3,757,421 | `1FFB904D7A85C0C5DA7C1B204D367CF049443393D8F05C61EB5A4F7BF7C7F78D` |
| `relics/2026-12-20_6b86cb7/installed/CLAP/Spectral Orgasm.clap` | `C:\Program Files\Common Files\CLAP\Spectral Orgasm.clap` (archived copy) | 2026-12-20T11:32:14Z | 7,775,232 | `1B1ED22F2BB91317E44064F39F56C9D8D3A3954757AE04D790754E6790E1F781` |
| `relics/2026-12-20_6b86cb7/installed/VST3/Spectral Orgasm.vst3` | `C:\Program Files\Common Files\VST3\Spectral Orgasm.vst3\Spectral Orgasm.vst3` (archived copy; non-standard flat path) | 2026-12-20T11:32:14Z | 7,775,232 | `1B1ED22F2BB91317E44064F39F56C9D8D3A3954757AE04D790754E6790E1F781` |

Known version: Spectral Orgasm 0.1.0 win64, commit `6b86cb7`, installer version 0.1.0
(CLAP + VST3 components); older than the 2026-12-22 `76EC534B…` bundle and lacks Phase 8
envelope shaping. Old — do not use.

---

## Old builds left in `target/` — do not use

Per instruction, `target/` was left untouched; these legacy build artifacts remain where they
were found. Status for all: **old, left in `target/`, do not use**; commits are unknown.

| Path | Date (UTC) | Size (B) | SHA-256 | Notes |
|---|---|---:|---|---|
| `target\release\standalone_ui.exe` | 2026-08-27T02:17:03Z | 7,793,664 | `2753212FC0F199EF288B3E15093355201C61B3FF273E62349BA04C78F7BD3A89` | Legacy standalone UI build |
| `target\release\spectral_orgasm_clap.dll` | 2026-08-27T01:07:06Z | 8,027,648 | `B5C6BFA610725F2F8AEFFEC583F1F93D40D7F933CC5CFB248BD9312264EA004C` | Legacy pre-nice-plug-migration `*_clap.dll` artifact |
| `target\release\spectral_orgasm_vst3.dll` | 2026-08-27T01:07:06Z | 8,027,648 | `B5C6BFA610725F2F8AEFFEC583F1F93D40D7F933CC5CFB248BD9312264EA004C` | Same legacy build, `*_vst3.dll` name |
| `target\mac_exports\downloaded\extracted\Spectral Orgasm.clap\Contents\MacOS\Spectral Orgasm` | 2026-10-25T03:58:32Z | 13,168,240 | `8F06AD42E811F6E2E8DB718051AD6163B12E69DDB988D21631E9DAA9036191B5` | Old macOS CLAP binary |
| `target\mac_exports\downloaded\Spectral-Orgasm-macOS-CLAP.zip` | 2026-10-25T14:58:51Z | 6,022,584 | `10A2DB94843682F15EB2B2DA3BD55D3280CC25CD919A466DD8BC9AE1AC1CF163` | Zip of the old macOS CLAP export |

Not plugin builds (also left in `target/`): `target\release\preview.exe` (current preview
harness), `target\debug\preview.exe` (stale debug intermediate), `xtask` executables.

---

## Archive notes

- `dist/` and `installer_output/` remain as empty directories in the repo root after the moves.
- Empty `Previous Working build of the vst plugin/` was removed; `Downloads\spectral_orgasm.vst3`
  was moved whole into `relics/2026-10-25_unknown/Downloads_spectral_orgasm.vst3/`.
- No build script, Cargo config, `xtask`, DAW scan path, or `installer.iss` references `relics/`.
