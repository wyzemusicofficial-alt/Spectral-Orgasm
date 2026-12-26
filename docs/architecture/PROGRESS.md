# Architecture deepening — progress

## State

- **Phase:** 5 (verify and hand off), then **stop**; next candidate only when the owner asks.
- **Chosen candidate:** 1, block snapshot out of `process()` (owner, 2026-12-24).
- **Branch:** `arch/deepening`, from `7565ba9` (not pushed).
- **Next step:** none until the owner asks for the next candidate. Owner report, 2026-12-24: tried the new build, "working perfectly fine" (individual checklist items not specified).

## Candidate 7: per-band parameter view (done 2026-12-25)

- **Phase:** 5, stopped. Branch `arch/band-view`, from `arch/preset-library` (`867ca5f`), not
  pushed. The owner asked for it to run without stops.
- **Plan:** `docs/architecture/PLAN-band-view.md`; decision ADR-0021. Code commit `de6f3cd`.
- Gates: 150 passed / 0 failed / 6 ignored; fmt, clippy, bench build and bundle pass;
  clap-validator 44 run, 33 passed, 0 failed, 0 warnings, 11 skipped.
- Screenshots before and after: sections view identical; knob cards identical (only the live
  analyzer differs).
- Bundles (identical), SHA-256
  `7627909D7EAA756F1DE5319A89F300DDB1BCD6731DFBCAB672EDA01333657AE1`. FL Studio check not done.
- Owner, 2026-12-25 (FL Studio): the band controls, automation, reopening the window and a
  44.1 to 48 kHz change all work. An older saved project was not mentioned.
- **Next step:** none until the owner asks. Start from `arch/band-view`. Left: 4, 5, 6, 8.

## Candidate 2: preset library module (done 2026-12-25)

- **Phase:** 5, stopped. Branch `arch/preset-library`, from `feature/open-preset-folder`
  (`35a581e`), not pushed. The owner asked for this and list scrolling at once, so there was no
  separate grilling or plan approval.
- **Plan:** `docs/architecture/PLAN-preset-library.md`; decision ADR-0020.
- Commits: `d6065a2` (tests through simulated clicks), `554e4b4` (refactor), `845d51a`
  (scrolling, a feature, and docs).
- Gates on the final build: 149 passed / 0 failed / 6 ignored; fmt, clippy, bench build and
  bundle pass; clap-validator 44 run, 33 passed, 0 failed, 0 warnings, 11 skipped.
- The three `manager.rs` tests moved to `library.rs` with the same checks.
- Bundles (identical), SHA-256
  `884D109216BC8FC542C5ACF3863723DD60F02588C1373BF492D6637512001188`. FL Studio check not done.
- Bug 25 (Enter in the name field) and bug 15 (hidden footer) were fixed afterwards, on the
  owner's request, along with the folder icon.
- **Next step:** none until the owner asks. Start from `arch/preset-library`.
## Since the last candidate (feature work, outside this pass)

- Branch `feature/open-preset-folder`, from `arch/deepening`, not pushed: preset FOLDER button,
  import dialog starts in the preset folder, imports never overwrite, factory presets, preset
  list click fix. Candidate 2 then branched from it.
- Owner, 2026-12-25: the whole preset list is clickable in VST3 and CLAP.

## Design decisions (owner)

1. Only the parameters-to-DSP translation moves. Latency reporting, the sample loop and the
   analyzer feed stay in `process()`.
2. It lives in its own private module; `src/dsp/` and `src/params.rs` gain no new dependency.
3. Name: `src/snapshot.rs`, `snapshot::read(&SpectralOrgasmParams) -> ProcessingValues`; the
   idea is the "block snapshot" (`GLOSSARY.md`). `ProcessingValues` is not renamed.
4. Testing: characterisation through the real `process()` first, then field-level tests beside
   `snapshot::read`. Existing tests stay untouched.

**Plan:** `docs/architecture/PLAN-block-snapshot.md` — approved by the owner 2026-12-24.

## Results

| Step | Commit | Gates |
|---|---|---|
| 1 characterisation tests | `4a1cb8a` | pass, 125 passed / 0 failed / 5 ignored |
| 2 move the translation | `d2ab4c9` | pass, 125 / 0 / 5, every hash unchanged |
| 3 field-level tests | `ea2b0b2` | pass, 128 / 0 / 5 |
| 4 documentation | follows | see the session handoff |

clap-validator after each code step: 44 run, 33 passed, 0 failed, 0 warnings, 11 skipped.
New tests were seen to fail against temporary breakage (swapped mid/high parameters, an
allocation and an unconditional latency report in `process()`, a changed clip sample, a
swapped comb delay), all reverted.

## Facts established in Phase 2

- A test in `tests/` can drive the real `SpectralOrgasm::process()` with no production edits
  (throwaway probe, run and deleted): default parameters gave bit-identical output to
  `SpectralProcessor` driven directly (0 of 4096 frames differ, 44.1 kHz stereo), and changing
  `mid_attack` changed the output.
- `SpectralOrgasm::default()` builds the preset bar, which creates the user preset folder and
  seeds `Clean.json` if missing. Plugin-level tests therefore touch that real folder.
- **Report:** `%TEMP%\opencode\architecture-review-2026-12-24_18-59-27.html` (outside the repo).

## Survey candidates

1. Block snapshot out of `process()` — Strong (recommended)
2. Preset library module behind the preset strip — Strong
3. Preset save/load driven by the parameter map — Strong
4. One envelope-pair module — Worth exploring
5. Channel processor owns rate change, routing, Web fade — Worth exploring
6. One frame flow (oversampler loop and stereo modes) — Worth exploring
7. Per-band parameter view — Worth exploring
8. Crossover owns its displayed response — Speculative

Bugs found during the survey are logged in
`knowledge/04 - Development/Known Bugs and Technical Debt.md` (17-22 and one hypothesis).

## Working tree left alone

`FINAL_REPORT.md` (standing owner deletion, unstaged) and the owner's untracked files:
`Graphical Assets/`, `HANDOFF.md`, `NEW_AGENTS_(currently-in-draft).md`, `docs/NEXT_MEGAPROMPT.md`,
`docs/PROJECT_OVERVIEW.md`, `docs/prompts/`, `opencode.jsonc`.

## Decisions

- 2026-12-24 (owner): commit the drag-to-resize work on `gui-neon` (`7565ba9`), then branch.
- 2026-12-24 (owner report): drag-to-resize tried in FL Studio, "worked perfectly smooth".
  Plugin format and the individual `MANUAL_TESTS.md` checks were not specified.
- `codebase-design` and `improve-codebase-architecture` are available. `grilling` and
  `domain-modeling` are not installed; their discipline is followed inline. Nothing installed.

## Baseline (2026-12-24, source at `7565ba9`)

Toolchain: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1 (5f94df478 2026-08-27)`,
`clap-validator 0.4.1` (`%TEMP%\opencode\clap-validator\clap-validator.exe`).

## Gates (every step must pass all of these)

| Gate | Baseline result |
|---|---|
| `cargo fmt --all -- --check` | pass |
| `cargo test` | 121 passed / 0 failed / 4 ignored |
| `cargo clippy --all-targets -- -D warnings` | pass |
| `cargo bench --no-run` | pass (3 bench executables) |
| `cargo xtask bundle spectral_orgasm --release` | pass |
| `clap-validator validate "target\bundled\Spectral Orgasm.clap"` | 44 run: 33 passed / 0 failed / 0 warnings / 11 skipped |

Bundles (7,836,672 bytes each, identical to each other), SHA-256
`CB78DB82978E8E818352059A2D158163940519473CE3EBF9F8A27F8B1EF17E0A`:

- `target\bundled\Spectral Orgasm.clap`
- `target\bundled\Spectral Orgasm.vst3\Contents\x86_64-win\Spectral Orgasm.vst3`

The bundle this replaced (2026-12-22 21:54, same size) had SHA-256 `A0CD9210…0771BF1`. A rebuild
changes the hash, so hashes identify a particular build and do not show that the source differs.

Plan-specific checks: none yet.

## Candidate 3: preset save/load driven by the parameter map

- **Phase:** 2 (design questions), started at the owner's request 2026-12-24.
- **Facts (checked with a throwaway test, since deleted):** preset keys equal the 57 parameter
  IDs. `param_map()` follows declaration order. Walking it in three passes (float, bool, int)
  keeps today's gesture order for floats and ints; among bools only, the six solo/bypass flags
  would move ahead of `safety_clip`, `dc_blocker`, `clip_soft`.
- **Owner decisions:** (1) accept the three-pass gesture order; (2) walk `param_map()` with
  `unsafe` kept in one private function.
- **Plan:** `docs/architecture/PLAN-preset-mapping.md` - approved by the owner.

| Step | Commit | Result |
|---|---|---|
| 1 characterisation tests | `714332c`, `1003cdb`, `b63652c` | 133 / 0 / 6 |
| 2 save by walking | `e2206f0` | 133 / 0 / 6, saved bytes unchanged |
| 3 load by walking | `4eefc42` | 133 / 0 / 6, only the agreed switch order edited |
| 4 documentation | follows | see the session handoff |

`714332c` alone lacks the three load records (git-ignored `*.log`); `b63652c` adds them.
In step 3 one gate run failed with `LNK1104` (a locked test program); the rerun passed.
