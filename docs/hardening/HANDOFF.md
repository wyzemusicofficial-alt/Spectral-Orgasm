# HANDOFF (updated: 2026-12-14, by lead agent)

## Objective
Hardening Phases 3.5-8 on branch `gui-neon`: fix the CLAP validator failures, write the
Tier C proposals, run the gates, review adversarially, record lessons and the final report.
All of that is now done and verified.

## Hard rules (abbreviated)
- No param ID/range/default changes; preset v1 stays loadable. Audio thread: no
  alloc/lock/panic/I-O. No blanket `cargo fmt`; don't touch `installer.iss`,
  `Graphical Assets/`, `opencode.jsonc`. One cargo at a time on `target/`.
- Verify every claim with a command; commit per phase; no forced debug toggles.

## Phase checklist
| Phase | Status | Evidence |
|---|---|---|
| 0-2 | DONE+VERIFIED (prior session) | PROGRESS.md / READOUT_VERIFICATION.md |
| 3 (B1) | DONE+VERIFIED (prior session) | 34dc7b1, eaab4fc |
| 3.5 CLAP failures | DONE+VERIFIED | 215e1ca, d8ea59d, 7fad267, ae1af11, fa9c6c0; 33/0/0/11 |
| 4 Proposals | DONE | 65bbb82; `docs/proposals/` (5 + README) |
| 5 Gates | DONE | `docs/bench_after.md`; 6d34844; gates below |
| 6 Adversarial | DONE | `docs/hardening/ADVERSARIAL_REVIEW.md`; d06ac0e, fa9c6c0 |
| 7 Lessons | DONE | `LESSONS_NICE_PLUG.md` (cited to file:line) |
| 8 Final report | DONE | `FINAL_REPORT.md`; PROGRESS/Logs/vault updated |

## Current step
Nothing half-done. Working tree contains only the Phase 7/8 docs to commit:
LESSONS_NICE_PLUG.md, FINAL_REPORT.md, docs/bench_after.md,
docs/hardening/ADVERSARIAL_REVIEW.md, ADR-0009 + index, Project Status, Threading,
PROGRESS.md, Logs.MD, HANDOFF.md.

## Next action
`git add` the files above (never `Graphical Assets/` or `opencode.jsonc`) and commit as
`docs(hardening): add final report, lessons and Phase 7-8 artifacts`. Then the branch is
ready for review; the remaining work is manual FL Studio testing and upstreaming the
vendored patches.

## Decisions made & why
- Worked on `gui-neon` so final gates validate the shipping tree.
- Vendored nice-plug 0.3.0 because both state defects live in the CLAP wrapper
  (`ADR-0009`). Enabled `unsafe_flush_denormals` instead of hand-written FTZ.
- Fixed-decimal param formatters because default `f32` text does not round-trip.
- `Clean` fixture generated from `Preset::clean()`: presets.rs and all defaults are
  unchanged from `pre-hardening`, so no value was invented.

## Verified facts (final tree)
- `cargo check --all-targets`: pass.
- `cargo clippy --all-targets -- -D warnings`: pass, no warnings.
- `cargo test`: **35 passed / 0 failed / 2 ignored**.
- `cargo bench`: stereo 452.51 ns, web 472.08 ns, full chain 169.79 ns
  (pre-hardening 481.70 / 496.60 / 183.00). See `docs/bench_after.md`.
- `cargo xtask bundle ... --release`: pass; CLAP + VST3 both 2026-12-14 23:03.
- Preview release binary launched and stayed alive (pid confirmed, then closed).
- clap-validator 0.4.1: **33 success / 0 failed / 0 warnings / 11 skipped**;
  `state-invalid-random`, all three `state-reproducibility-*`, `param-conversions` and
  `process-audio-denormals` are `success`.
- 41 parameter IDs before and after; only display formatters changed in `params.rs`.
- Web-hash count verified from the test matrix: **32**, not 16 (Logs.MD corrected).

## Unverified assumptions / known gaps
- FL Studio hand tests not run (list in `FINAL_REPORT.md`).
- `docs/hardening/MEGAPROMPT.md` is still "PENDING PASTE"; its content was not invented.
- Host-state restore for IDs absent from old state is assumed, tested only at JSON preset
  level.
- Vendored patch should be upstreamed; proposal CPU/latency figures are estimates.

## Subagent log
- 02 band solo/bypass: accepted, citations spot-checked.
- 03 soft clip: accepted, transfer table re-derived.
- 04 oversampling: accepted, EnumParam API verified against 0.3 source.
- 01 envelope multipliers: draft had a false "smoothers are active" claim; corrected
  directly after the subagent hit the free-model limit.
- 05 stereo/mid-side: subagent hit the free-model limit; written by the lead agent.
- Phase 6 reviewers were not spawned (rate limit); the three lenses were run by the lead.

## Repo state
- Branch `gui-neon`; last code commit `fa9c6c0`; docs commit pending.
- Modified: PROGRESS.md, Logs.MD, HANDOFF.md, Project Status, Threading, ADR Index.
- Untracked (to commit): LESSONS_NICE_PLUG.md, FINAL_REPORT.md, docs/bench_after.md,
  docs/hardening/ADVERSARIAL_REVIEW.md, ADR-0009.
- Untracked and must stay so: `Graphical Assets/`, `opencode.jsonc`.

## Gotchas
- Windows PowerShell; `%TEMP%\opencode` for logs and validator.
- clap-validator 0.4.1 at `%TEMP%\opencode\clap-validator\clap-validator.exe`; its JSON is
  pretty-printed after INFO lines — parse from the first line that is exactly `{`.
- Criterion compares to its stored B1 run, not `docs/bench_baseline.md`.
- `Cargo.lock` has no crates.io source/checksum for nice-plug after `[patch.crates-io]`.
