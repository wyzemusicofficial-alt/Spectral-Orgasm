# HANDOFF (updated: 2026-12-13, by lead agent)

## Objective
Finish hardening Phases 4-8 on branch `gui-neon`, plus fix the CLAP validator failures
(invalid-state crash, state reproducibility, param conversions, denormal cost).

## Hard rules (abbreviated)
- No param ID changes; preset v1 stays loadable. Audio thread: no alloc/lock/panic/I-O.
- No blanket `cargo fmt`; don't touch `installer.iss`, `Graphical Assets/`, `opencode.jsonc`.
- One cargo at a time on `target/`. Verify every claim with a command; cite evidence.
- Commit per phase/sub-task; no forced debug toggles; green tests before commit.

## Phase checklist
| Phase | Status | Evidence |
|---|---|---|
| 0-2 | DONE+VERIFIED (prior session) | PROGRESS.md / READOUT_VERIFICATION.md |
| 3 (B1) | DONE+VERIFIED (prior session) | 34dc7b1, eaab4fc |
| 3.5 CLAP failures | DONE+VERIFIED (fixes uncommitted) | clap-validator 33 success / 0 fail / 11 skip |
| 4 Proposals | NOT STARTED | docs/proposals missing |
| 5 Gates | NOT STARTED | docs/bench_after.md missing |
| 6 Adversarial | NOT STARTED | |
| 7 Lessons | NOT STARTED | LESSONS_NICE_PLUG.md missing |
| 8 Final report | NOT STARTED | FINAL_REPORT.md missing |

## Current step
Phase 3.5 fixes are implemented and validated. Committing them in focused commits
(baseline doc, vendor patch, param formatting, denormal feature), then moving to Phase 4.

## Next action
Create `docs/hardening/clap_validation_after.md` with the post-fix JSON summary, then
`git add`/commit: (1) baseline doc, (2) vendor patch + PATCHES.md, (3) params formatter
+ test, (4) Cargo.toml denormal feature.

## Decisions made & why
- Work on `gui-neon` (contains hardening + GUI work) so final gates validate shipping code.
- Patch nice-plug locally (`vendor/nice-plug-0.3.0` via `[patch.crates-io]`) because both
  state defects are inside the CLAP wrapper and unreachable from plugin code.
- Enable nice-plug's `unsafe_flush_denormals` feature instead of hand-written FTZ code:
  the wrapper already brackets `process_wrapper` with FTZ (vendor `src/wrapper/util.rs:195`).
- Fixed-decimal `value_to_string` formatters because default `f32` Display does not
  round-trip for skewed ranges; coarser decimals are idempotent.

## Verified facts (this session)
- `cargo test`: 30 lib + 1 golden + 2 robustness + 1 rt_alloc = 34 passed, 0 failed.
- `cargo xtask bundle spectral_orgasm --release`: success; both bundled artifacts refreshed.
- `clap-validator 0.4.1 validate --json`: **33 success, 0 failed, 0 warnings, 11 skipped**.
  `state-invalid-random`, `state-reproducibility-{basic,binary,buffered}`,
  `param-conversions`, `process-audio-denormals` all success.
- `param_text_conversion_is_stable` passes for all 41 params × 101 normalized steps.
- No debug toggles found in `SpectralOrgasmEditor::new()` / GUI source.
- Editor `initial_editor.take()` is safe: nice-plug creates the editor exactly once at
  wrapper construction (registry `src/wrapper/clap/wrapper.rs:766`).

## Unverified assumptions / known gaps
- FL Studio hand tests not run (save/load project, reopen editor, bypass, automation).
- `docs/hardening/MEGAPROMPT.md` is still a placeholder ("PENDING PASTE").
- The vendored patch is a local workaround, not an upstream fix; see `PATCHES.md`.

## Subagent log
(none yet this session)

## Repo state
- Branch `gui-neon`; last commit `8d9f3eb`.
- Modified: `Cargo.toml`, `Cargo.lock`, `src/params.rs`.
- Untracked: `vendor/`, `docs/hardening/HANDOFF.md`,
  `docs/hardening/clap_validation_baseline.md`, `Graphical Assets/`, `opencode.jsonc`.
- `Graphical Assets/` and `opencode.jsonc` must stay untouched/uncommitted.

## Files touched this session
- `vendor/nice-plug-0.3.0/` (new vendored crate; clap wrapper patched)
- `vendor/nice-plug-0.3.0/PATCHES.md` (new)
- `Cargo.toml`, `Cargo.lock` (patch + denormal feature)
- `src/params.rs` (round-trip-safe formatters + test)
- `docs/hardening/HANDOFF.md`, `docs/hardening/clap_validation_baseline.md`

## Gotchas
- Windows PowerShell; `%TEMP%\opencode` preferred. cargo locks `target/`.
- clap-validator 0.4.1 at `%TEMP%\opencode\clap-validator\clap-validator.exe`.
- Validator logs INFO lines on stdout before the JSON; parse from the first line `{`.
- `Cargo.lock` loses the crates.io source/checksum for nice-plug after the patch (expected).
