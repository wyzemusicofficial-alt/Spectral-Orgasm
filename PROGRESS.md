# Hardening progress

Branch: `hardening`
Started: 2026-12-10 (local, +11:00)
Baseline commit: `91aa7f3` (`chore: checkpoint working tree before hardening`)

## Phase status

| Phase | Status | Notes |
|---|---|---|
| 0 — Recon + claim verification | in progress | build/test/bench/bundle recorded; claims being checked |
| 1 — Safety net | not started | golden DSP, RT-allocation, robustness |
| 2 — Tier A | not started | A1 refuted; A2–A6 pending |
| 3 — Tier B | not started | comb delay |
| 4 — Tier C | not started | proposals only |
| 5 — Verification gates | not started | |
| 6 — Adversarial review | not started | |
| 7 — Lessons | not started | |
| 8 — Final report | not started | |

## Commands run

| Command | Result |
|---|---|
| `git switch -c hardening` | branch created; baseline checkpoint committed |
| `cargo build` | pass, 1m09s |
| `cargo test` | pass, **20 tests** |
| `cargo bench --no-run` | pass, 2m55s |
| `cargo xtask bundle spectral_orgasm --release` | pass; CLAP + VST3 bundles produced |
| `cargo bench --bench dsp_benchmarks` | pass; baseline saved to `docs/bench_baseline.md` |

## Next

- Write `READOUT_VERIFICATION.md`.
- Add Phase 1 tests and commit them before any DSP/GUI change.
