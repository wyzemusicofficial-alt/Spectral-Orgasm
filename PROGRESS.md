# Hardening progress

Branch: `hardening`
Started: 2026-12-10 (local, +11:00)
Pre-hardening baseline: `4bd22ce` — tag `pre-hardening`
(`chore: snapshot pre-hardening working tree`)

## Phase status

| Phase | Status | Notes |
|---|---|---|
| 0 — Recon + claim verification | done | build/test/bench/bundle recorded; claims in `READOUT_VERIFICATION.md` |
| 1 — Safety net | done | golden DSP, RT-allocation, robustness; robustness exposed a pre-existing NaN leak, fixed in `fix(dsp)` |
| 2 — Tier A | done | A1 refuted; A2–A6 implemented |
| 3 — Tier B | not started | comb delay interpolation / capacity |
| 4 — Tier C | not started | proposals only |
| 5 — Verification gates | not started | |
| 6 — Adversarial review | not started | |
| 7 — Lessons | not started | |
| 8 — Final report | not started | |

## Commit sequence (after history correction)

| Commit | Purpose |
|---|---|
| `4bd22ce` | `chore: snapshot pre-hardening working tree` (tag `pre-hardening`) |
| `1dee227` | `test: add golden DSP and RT-allocation safety nets` |
| `2451d55` | `fix(dsp): sanitize non-finite output before clamping` |
| `ca6d067` | `fix(gui): correct protection-stage caption` |
| `5b6a8f7` | `fix(gui): derive analyzer band curves from LR4 coefficients` |
| `c090e98` | `perf(spectrum): replace O(n) front-drain with a fixed ring` |
| `270d80e` | `ci: run build, tests, benches and clippy on Windows` |
| `a1c9e47` | `docs: refresh stale Slint-era documentation` |

The pre-correction branch is preserved as `backup/hardening-pre-correction`
(tag `backup/pre-correction-hardening`) if anything needs to be recovered.

## Commands run

| Command | Result |
|---|---|
| `cargo build` | pass, 1m09s |
| `cargo test` | pass, **27 tests** (23 lib + 1 golden + 2 robustness + 1 RT-alloc) |
| `cargo bench --no-run` | pass, 2m55s |
| `cargo xtask bundle spectral_orgasm --release` | pass; CLAP + VST3 bundles produced |
| `cargo bench --bench dsp_benchmarks` | pass; baseline saved to `docs/bench_baseline.md` |
| `cargo clippy --all-targets` | clean |
| fresh `git worktree add` of `pre-hardening` + `cargo build` | pass, 1m17s |
| `cargo test` after A2–A6 | pass, 27 tests, golden hashes unchanged |

## Phase 1 result

- Golden matrix: 5 signals × 2 sample rates × 4 chunk sizes × 20 configs = 800 cases
  (`tests/golden/hashes.golden`; `.golden` because `.gitignore` ignores `*.txt`).
- RT-allocation test covers `SpectralProcessor::prepare_block` + per-sample stereo/mono
  with parameter and mode changes; zero allocations after warm-up.
- Robustness test found that NaN on the dry path survived the mix/delta and `clamp()`.
  Fixed in `src/dsp/chain.rs` by replacing non-finite output with silence before the
  protection stages. Golden hashes are unchanged (finite signals).

## Tier A result

- **A1** — REFUTED. `Plugin::editor()` is documented as queried once at instance
  creation (`nice-plug-core-0.3.0/src/plugin.rs:170-180`); each open calls
  `Editor::spawn()` (`editor.rs:208-244`). No code change.
- **A2** — caption now "DC blocker at input • safety clip at output".
- **A3** — analyzer curves evaluated from the real `BiquadCoeffs` LR4 response + test.
- **A4** — spectrum rolling window is a fixed `[f32; 2048]` ring; no `Vec::remove(0)`.
- **A5** — `.github/workflows/ci.yml` runs build/test/bench-compile/clippy on Windows.
- **A6** — README, MEMORY and vault docs refreshed; `.cargo/config.toml` comment fixed.
  `src/gui/mod.rs.bak` and the empty `Spectral_Orgasm` were removed during the earlier
  A6 pass (see `Logs.MD` for the caveat).

## Next

- Phase 3 (B1): comb delay — fractional/interpolated delay and buffer capacity that
  covers 50 ms at the maximum supported sample rate. This changes DSP output, so it must
  regenerate the affected web-on golden hashes deliberately and re-run benches.
- Phase 4: Tier C proposals.
- Phases 5–8: verification gates, adversarial review, lessons, final report.
