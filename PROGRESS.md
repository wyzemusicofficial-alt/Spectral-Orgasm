# Hardening progress

Branch: `hardening`
Started: 2026-12-10 (local, +11:00)
Baseline commit: `91aa7f3` (`chore: checkpoint working tree before hardening`)

## Phase status

| Phase | Status | Notes |
|---|---|---|
| 0 — Recon + claim verification | done | build/test/bench/bundle recorded; claims in `READOUT_VERIFICATION.md` |
| 1 — Safety net | done | golden DSP, RT-allocation, robustness; robustness exposed a pre-existing NaN leak, fixed in `fix(dsp)` commit |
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

## Phase 1 result

- Golden matrix: 5 signals × 2 sample rates × 4 chunk sizes × 20 configs = 800 cases.
- RT-allocation test covers `SpectralProcessor::prepare_block` + per-sample stereo/mono
  with parameter and mode changes; zero allocations after warm-up.
- Robustness test found that NaN on the dry path survived the mix/delta and `clamp()`.
  Fixed in `src/dsp/chain.rs` by replacing non-finite output with silence before the
  protection stages. Golden hashes are unchanged (finite signals).

## Next

- Tier A: A2 caption, A3 analyzer curves, A4 spectrum drain, A5 CI, A6 docs/hygiene.
- A1 is dropped as REFUTED (nice-plug calls `editor()` once at construction).
