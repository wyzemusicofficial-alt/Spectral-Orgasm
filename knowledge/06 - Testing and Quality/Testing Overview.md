---
title: Testing Overview
role: quality
verification: verified
verified_on: 2026-12-18
test_run: "2026-12-18 - cargo test PASS: 71 passed, 0 failed, 3 ignored (rustc 1.99.1, x86_64-pc-windows-msvc)"
bench_run: "2026-12-18 - 13 criterion cases; full stereo 298.59 ns, web 317.53 ns, full chain 122.39 ns (docs/bench_after.md)"
sources: [src/dsp/, src/presets.rs, src/gui/, src/params.rs, tests/, benches/, .github/workflows/]
---

# Testing Overview

What test coverage exists, what it proves, and what it doesn't. Verified against source
**2026-12-18**. `cargo test` on this machine: **71 passed, 0 failed, 3 ignored** (the
ignored tests are the golden/fixture generators and the expensive release `full_sweep`).

## Unit tests (inline `#[cfg(test)]`, `cargo test --lib`)

| Module | Tests | What they assert |
|---|---|---|
| `dsp::transientshaper` | `test_envelope_follower`, `test_transient_processor`, `envelope_rejects_non_finite_input` | impulse raises/decays the envelope; silence → 0; `process(1.0, 6 dB, 0)` ≤ 0.9; non-finite guard |
| `dsp::biquad` | 3 | `test_linkwitz_riley_flat_response`, `test_biquad_stability`, `allpass_matches_lr4_low_plus_high_sum`; LR4 sum flatness; 10 000 LP samples stay finite; low-band all-pass compensation |
| `dsp::combfilter` | 8 | impulse/finite output, no runaway, fractional interpolation, glide on delay change, 384 kHz max delay, rate-change delay preservation, invalid input, 384 kHz glide termination |
| `dsp::chain` | 6 | neutral routing keeps original sum; all 8 solo masks; bypass/solo precedence; ramp linearity + endpoint snapping; click bound; gain ramp exact endpoint |
| `params` | 2 | text round-trip for all 37 float params × 101 steps; gain `-inf`/`mute`/`off` parsing and near-min value |
| `presets` | 9 (+1 ignored) | JSON round-trip, filename sanitization, Clean == factory defaults, Clean JSON, seed-once/never-overwrite, pre-hardening v1 fixture, solo/bypass flag persistence, deterministic P1 recall (47 balanced gestures), partial overlay/reset |
| `gui::widgets` | 4 | drag changes the knob; right-click / double-click reset; right-drag does not move it |
| `gui::settings` | 5 | round-trip, missing file default, malformed file rejected, scale clamped, out-of-range clamp |
| `gui::analyzer` | 1 | real `BiquadCoeffs` LR4 curve −6.02 dB at cutoff, ~24 dB/oct, flat three-band sum |
| `spectrum` | 2 | ring order of most-recent samples; no spectrum before the window fills |

## Integration tests (`tests/`)

| File | Tests | Coverage |
|---|---|---|
| `golden_dsp.rs` | 1 (+1 ignored generator) | FNV-1a hashes of **880** deterministic renders: 5 signals × 2 rates × 4 chunk sizes × 22 configs. Includes `solo_low`/`bypass_mid`; regenerated in a dedicated Phase 0 commit — 704 non-silence hashes changed (D5/D4 SOUND A), 176 silence hashes identical, no keys added/removed. |
| `dsp_correctness.rs` | 23 (+1 ignored) | Phase 0 coverage T1–T9: flatness and phase-matched Mix/Delta, invalid/overflow recovery, block invariance (blocks 1/32/64/127/512/1024), Web fade/clear + stale history, automation characterization/ceilings, gain true-mute/ramp. Ignored `full_sweep` (release only) runs analytic + real-render wide split/tone sweeps. |
| `rt_alloc.rs` | 2 | thread-local counting allocator asserts **zero allocations** across `prepare_block` + per-sample processing while parameters, modes, solo/bypass masks, gains (to mute/back), Web reversals, flags and split compensation change every block; also rapid-reversal 4096-step sweep. |
| `robustness.rs` | 2 | NaN/∞/huge inputs through mono and stereo paths stay finite and within the ±2 ceiling |

## Benchmarks (performance, not correctness)

See [[Benchmarks]] - criterion, 13 cases (seven original cases plus Phase 0
corrected-path cases). Latest recorded run (`docs/bench_after.md`, 2026-12-18):
stereo 298.59 ns, web-on 317.53 ns, full chain 122.39 ns per stereo sample;
Mix 50% 298.16 ns, Delta 298.19 ns, muted gain 102.47 ns, active gain ramp 136.98 ns,
512-frame Web-toggle block 166.99 µs.

## Verified coverage gaps

- **Host wrapper not covered by the RT test** — `tests/rt_alloc.rs` exercises
  `SpectralProcessor`, not the nice-plug `Buffer` iteration and rtrb push in
  `SpectralOrgasm::process()`.
- **No DAW/plugin-load smoke test by an agent** — FL Studio load is only observed through
  owner screenshots. `clap-validator` is run manually (green as of 2026-12-14: 33/0/0/11).
- **GUI interactions beyond knobs** - analyzer drag clamps, preset-bar clicks and the S/B
  chips have no automated interaction test; `MANUAL_TESTS.md` covers the S/B chips.
- **Host `ParamSetter` wiring in presets** - `src/presets.rs` tests deterministic P1
  apply (47 balanced begin/set/end gestures) through a fake `ParamSetter`, and flag
  round-trip at the JSON layer; the real GUI-to-host callback path remains a manual test.
- **CI** runs build/test/bench-compile/clippy on Windows (`.github/workflows/ci.yml`) but
  not clap-validator or the macOS workflow.

## How to run

```shell
cargo test                 # all tests
cargo test --lib           # lib-only (skips binaries)
cargo test --release --test dsp_correctness full_sweep -- --ignored --nocapture
cargo bench                # criterion (see [[Benchmarks]])
```

## Test run record (2026-12-18)

Environment: Rust **1.99.1**, target `x86_64-pc-windows-msvc`.

```
cargo test
running 44 tests   (lib; 43 pass, 1 ignored fixture generator)
running 24 tests   (dsp_correctness; 23 pass, 1 ignored full_sweep)
running 2 tests    (golden; 1 pass, 1 ignored generator)
running 2 tests    (robustness; 2 pass)
running 2 tests    (rt_alloc; 2 pass)
test result: ok. 71 passed; 0 failed; 3 ignored
```

The explicit release sweep `cargo test --release --test dsp_correctness full_sweep --
--ignored --nocapture` passes (5.56 s): 48 kHz analytic/real worst 0.075 dB, 44.1 kHz
0.071 dB, 96 kHz f32 low-split corner 0.370 dB logged separately; T2 98-tone Mix50 == wet
and neutral Delta residual 0. `cargo clippy --all-targets -- -D warnings` is clean.

## Current benchmark note (2026-12-18: Phase 0)

The Phase 0 re-run adds corrected-path benches (13 cases total) and refreshes the
current numbers: stereo **298.59 ns**, web-on **317.53 ns**, full chain **122.39 ns**
per sample, with Mix 50% 298.16 ns, Delta 298.19 ns, Mix 0% 298.47 ns, muted gain
102.47 ns, active gain ramp 136.98 ns and 512-frame Web-toggle block 166.99 µs
(≈326 ns/sample). Baseline comparison and investigation are in [[Benchmarks]] and
`docs/bench_after.md` §"Re-run after Phase 0 DSP correctness".

## Phases 0 test additions (2026-12-18)

- `tests/dsp_correctness.rs` T1–T9: T1 flatness, T2 Mix/Delta, T3 recovery, T4 block
  invariance, T5 Web, T6 in `presets.rs`, T7 automation ceilings/characterization, T8 RT
  allocation/benches, T9 gain mute/ramp.
- `tests/rt_alloc.rs` expanded to 2 tests with gain mute sweeps, invalid samples, rapid
  Web reversals, flags, compensation, mono/stereo: zero allocations.
- `benches/dsp_benchmarks.rs` adds corrected-path benches near the existing full-process
  bench: `mix50`, `mix0`, `delta`, `gain_muted`, `gain_ramp`, `block512_web_toggle`.

## Related

[[Benchmarks]] · [[Known Bugs and Technical Debt]] · [[Development Workflow]] ·
[[Current Priorities]]
