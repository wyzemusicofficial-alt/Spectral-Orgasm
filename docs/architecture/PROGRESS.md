# Architecture deepening — progress

## State

- **Phase:** 1 (survey) done — **stopped**, waiting for the owner to pick a candidate.
- **Chosen candidate:** none yet.
- **Branch:** `arch/deepening`, from `7565ba9` (not pushed).
- **Next step:** grill the chosen candidate (Phase 2).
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
