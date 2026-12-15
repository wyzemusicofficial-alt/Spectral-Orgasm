---
title: Testing Overview
role: quality
verification: verified
verified_on: 2026-12-15
test_run: "2026-12-15 - cargo test PASS: 41 passed, 0 failed, 2 ignored (rustc 1.99.1, x86_64-pc-windows-msvc)"
bench_run: "2026-12-15 - 7 criterion cases; full stereo 452.10 ns, web 470.70 ns, full chain 168.94 ns (docs/bench_after.md)"
sources: [src/dsp/, src/presets.rs, src/gui/, src/params.rs, tests/, benches/, .github/workflows/]
---

# Testing Overview

What test coverage exists, what it proves, and what it doesn't. Verified against source
**2026-12-15**. `cargo test` on this machine: **41 passed, 0 failed, 2 ignored** (the
ignored tests are developer generators for `hashes.golden` and `clean-v1.json`).

## Unit tests (inline `#[cfg(test)]`, `cargo test --lib`)

| Module | Tests | What they assert |
|---|---|---|
| `dsp::transientshaper` | `test_envelope_follower`, `test_transient_processor` | impulse raises/decays the envelope; silence → 0; `process(1.0, 6 dB, 0)` ≤ 0.9 |
| `dsp::biquad` | `test_linkwitz_riley_flat_response`, `test_biquad_stability` | LR4 sum flatness; 10 000 LP samples stay finite |
| `dsp::combfilter` | 8 tests | impulse/finite output, no runaway, fractional interpolation, glide on delay change, 384 kHz max delay, rate-change delay preservation, invalid input, 384 kHz glide termination |
| `dsp::chain` | 5 tests | neutral routing keeps the original sum; all 8 solo masks; bypass/solo precedence; ramp linearity + endpoint snapping; click bound over a solo transition |
| `params` | `param_text_conversion_is_stable` | value → text → value → text is idempotent for all 37 float params × 101 steps |
| `presets` | 7 tests (+1 ignored) | JSON round-trip, filename sanitization, Clean == factory defaults, Clean JSON, seed-once/never-overwrite, pre-hardening v1 fixture, solo/bypass flag persistence |
| `gui::widgets` | 4 tests | drag changes the knob; right-click / double-click reset; right-drag does not move it |
| `gui::settings` | 4 tests | round-trip, missing file default, malformed file rejected, scale clamped |
| `gui::analyzer` | 1 test | LR4 curve −6.02 dB at cutoff, ~24 dB/oct, flat three-band sum |
| `spectrum` | 2 tests | ring order of most-recent samples; no spectrum before the window fills |

## Integration tests (`tests/`)

| File | Tests | Coverage |
|---|---|---|
| `golden_dsp.rs` | 1 (+1 ignored generator) | SHA-free FNV-1a hashes of **880** deterministic renders: 5 signals × 2 rates × 4 chunk sizes × 22 configs. Includes `solo_low` and `bypass_mid`; every pre-2026-12-15 hash is unchanged. |
| `rt_alloc.rs` | 1 | thread-local counting allocator asserts **zero allocations** across `prepare_block` + per-sample processing while parameters, modes and the solo/bypass masks change every block |
| `robustness.rs` | 2 | NaN/∞/huge inputs through mono and stereo paths stay finite and within the ±2 ceiling |

## Benchmarks (performance, not correctness)

See [[Benchmarks]] — criterion, 7 cases (shaper steady/param-change, crossover, comb,
one-channel chain, full stereo process web-off/web-on). Latest recorded run
(`docs/bench_after.md`, 2026-12-15): stereo 452.10 ns, web-on 470.70 ns, full chain
168.94 ns per stereo sample.

## Verified coverage gaps

- **Host wrapper not covered by the RT test** — `tests/rt_alloc.rs` exercises
  `SpectralProcessor`, not the nice-plug `Buffer` iteration and rtrb push in
  `SpectralOrgasm::process()`.
- **No DAW/plugin-load smoke test by an agent** — FL Studio load is only observed through
  owner screenshots. `clap-validator` is run manually (green as of 2026-12-14: 33/0/0/11).
- **GUI interactions beyond knobs** — analyzer drag clamps, preset-bar clicks and the new
  S/B chips have no automated interaction test; `MANUAL_TESTS.md` covers the S/B chips.
- **No automated preset apply test through `ParamSetter`** — preset persistence is tested
  at the map/JSON level; host gesture wiring is compile-checked only.
- **CI** runs build/test/bench-compile/clippy on Windows (`.github/workflows/ci.yml`) but
  not clap-validator or the macOS workflow.

## How to run

```shell
cargo test                 # all tests
cargo test --lib           # lib-only (skips binaries)
cargo bench                # criterion (see [[Benchmarks]])
```

## Test run record (2026-12-15)

Environment: Rust **1.99.1**, target `x86_64-pc-windows-msvc`.

```
cargo test
running 38 tests   (lib; 37 pass, 1 ignored generator)
running 2 tests    (golden; 1 pass, 1 ignored generator)
running 2 tests    (robustness; 2 pass)
running 1 test     (rt_alloc; 1 pass)
test result: ok. 41 passed; 0 failed; 2 ignored
```

`cargo clippy --all-targets -- -D warnings` is clean. The last full gates run before this
feature (35 tests) is recorded in `docs/bench_after.md` and `FINAL_REPORT.md`.

## Related

[[Benchmarks]] · [[Known Bugs and Technical Debt]] · [[Development Workflow]] ·
[[Current Priorities]]
