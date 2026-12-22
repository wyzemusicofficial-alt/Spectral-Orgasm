---
title: Testing Overview
role: quality
verification: verified
verified_on: 2026-12-22
test_run: "2026-12-22 - cargo test PASS: 95 passed, 0 failed, 3 ignored (rustc 1.99.1, x86_64-pc-windows-msvc)"
bench_run: "2026-12-21 - 15 criterion cases; full stereo 311.49 ns, full chain 125.31 ns, curve1 shaper 10.71 ns (criterion means)"
sources: [src/dsp/, src/presets/, src/gui/, src/params.rs, tests/, benches/, .github/workflows/]
---

# Testing Overview

What test coverage exists, what it proves, and what it doesn't. Verified against source
**2026-12-22**. `cargo test` on this machine: **95 passed, 0 failed, 3 ignored** (the
ignored tests are the golden/fixture generators and the expensive release `full_sweep`).

## Unit tests (inline `#[cfg(test)]`, `cargo test --lib`)

| Module | Tests | What they assert |
|---|---|---|
| `dsp::transientshaper` | 8: `test_envelope_follower`, `test_transient_processor`, `envelope_rejects_non_finite_input`, `follower_step_response_reaches_63_percent_for_curve_0_and_1`, `curve_zero_is_bit_identical_to_original_expression`, `curve_one_differs_from_exponential_and_stays_bounded`, `effective_coefficients_match_curve_law`, `transient_processor_set_curve_forwards` | impulse raises/decays the envelope; silence → 0; `process(1.0, 6 dB, 0)` ≤ 0.9; non-finite guard |
| `dsp::biquad` | 3 | `test_linkwitz_riley_flat_response`, `test_biquad_stability`, `allpass_matches_lr4_low_plus_high_sum`; LR4 sum flatness; 10 000 LP samples stay finite; low-band all-pass compensation |
| `dsp::combfilter` | 9 | impulse/finite output, no runaway, fractional interpolation, glide on delay change, 384 kHz max delay, rate-change delay preservation, invalid input, 384 kHz glide termination, invalidated history matches fresh zeroed comb at 44.1/48/96/384 kHz |
| `dsp::chain` | 11 (adds `env_times_identity_matches_legacy_products`, `env_times_scales_as_specified`) | neutral routing keeps original sum; all 8 solo masks; bypass/solo precedence; ramp linearity + endpoint snapping; click bound; gain ramp exact endpoint; soft-clip transfer table/bounds/monotonicity, hard-path bit-identity via `to_bits()`, sign/denormal pass-through |
| `params` | 3 | text round-trip for all 43 float params x 101 steps; gain `-inf`/`mute`/`off` parsing and near-min value; shared gain formatter `-inf` mute rule |
| `presets` (`format` 11 + `manager` 1; +1 ignored) | 12 | JSON round-trip, filename sanitization, Clean == factory defaults, Clean JSON, seed-once/never-overwrite, pre-hardening v1 fixture, solo/bypass flag persistence, clip and `env_*` key round-trips, deterministic P1 recall (54 balanced gestures, legacy clip and env defaults), partial overlay/reset |
| `gui::widgets` | 14 (11 + 3 focus tests) | knob drag/right-click/double-click/shift; slider click-jump, drag follow, double-click reset, click-to-focus + keyboard Arrow/Shift/Home/End, arrow keys kept on the focused slider among neighbor widgets (focus lock filter), `-inf` gain badge formatting and disabled slider ignoring pointer; pointer-click focus and Space activation for toggle and accordion header |
| `gui::settings` | 5 | round-trip, missing file default, malformed file rejected, scale clamped, out-of-range clamp |
| `gui::analyzer` | 1 | real `BiquadCoeffs` LR4 curve −6.02 dB at cutoff, ~24 dB/oct, flat three-band sum |
| `spectrum` | 2 | ring order of most-recent samples; no spectrum before the window fills |

## Integration tests (`tests/`)

| File | Tests | Coverage |
|---|---|---|
| `golden_dsp.rs` | 1 (+1 ignored generator) | FNV-1a hashes of **1000** deterministic renders: 5 signals × 2 rates × 4 chunk sizes × 25 configs. Phase 8 adds `env_time_scale_0p5`, `env_time_scale_2`, `env_curve_1` (120 cases) in a separate commit; all 880 pre-Phase-8 hashes stayed byte-identical. Phase 0 regenerated 704 non-silence hashes (D5/D4 SOUND A), left 176 silence hashes identical and added no/removed no keys. |
| `dsp_recovery.rs` | 7 | T3 (D1) invalid/overflow/NaN recovery: DC blocker, detector, zero-control bit match, overflow, channel isolation, input-gain x2 across modes, mid-routing-ramp recovery. |
| `dsp_web_transitions.rs` | 4 | T5 (D2) Web mode: stale history not replayed after off, repeated toggles/reset leave clean buffers, 10 ms live-toggle fade, activation/reset does not fade. |
| `dsp_crossover_sum.rs` | 4 (+1 ignored) | T1 (D5) wet flatness across splits/corners and sample rates; T2 (D4) phase-matched Mix/Delta. Ignored `full_sweep` (release only) runs analytic + real-render wide split/tone sweeps. |
| `dsp_gain_ramp.rs` | 4 | T9 (D6): exact silence at minimum gain, anti-click gain ramp, NaN-while-muted recovery, bit-identical constant non-minimum gains. |
| `dsp_block_invariance.rs` | 2 | T4 static settings and aligned parameter events are block-invariant (blocks 1/32/64/127/512/1024). |
| `dsp_automation.rs` | 2 | T7 automation characterization and stepped controls stay finite/bounded. |
| `rt_alloc.rs` | 2 | thread-local counting allocator asserts **zero allocations** across `prepare_block` + per-sample processing while parameters, modes, solo/bypass masks, gains (to mute/back), Web reversals, flags, split compensation, the soft-clip path and global envelope shaping (`env_time_scale`, `env_slow_scale`, `env_curve` 0/1) change; also rapid-reversal 4096-step sweep |
| `robustness.rs` | 2 | NaN/∞/huge inputs through mono and stereo paths stay finite and within the ±2 ceiling; matrices run with hard and soft clip (`soft`, −6 dB threshold/6 dB knee/−1 dB ceiling) enabled |

Shared measurement/render helpers (neutral values, tone generators, mono/stereo renders,
level measurement) live in `tests/common/mod.rs`. The Phase 0 `tests/dsp_correctness.rs`
file was split into the six `dsp_*.rs` files on 2026-12-20 with test names unchanged.

## Benchmarks (performance, not correctness)

See [[Benchmarks]] - criterion, 15 cases (seven original cases, six Phase 0
corrected-path cases, the Phase 7 `full_process_stereo_sample_soft_clip` case and the
Phase 8 `transient_shaper_process_sample_curve1` case).
Latest recorded runs (2026-12-21): Phase 7 subset hard path 307.89 ns vs soft clip
301.98 ns per stereo sample; Phase 8 full 15-case run: full stereo 311.49 ns, web-on
328.56 ns, full chain 125.31 ns, `transient_shaper_process_sample` 10.70 ns and
`transient_shaper_process_sample_curve1` 10.71 ns (block-rate effective coefficients
keep the curved follower at the same cost as the exponential one). 2026-12-18 full run
(`docs/bench_after.md`): stereo 298.59 ns, web-on 317.53 ns, full chain 122.39 ns;
Mix 50% 298.16 ns, Delta 298.19 ns, muted gain 102.47 ns, active gain ramp 136.98 ns,
512-frame Web-toggle block 166.99 µs.

## Verified coverage gaps

- **Host wrapper not covered by the RT test** — `tests/rt_alloc.rs` exercises
  `SpectralProcessor`, not the nice-plug `Buffer` iteration and rtrb push in
  `SpectralOrgasm::process()`.
- **Owner manual FL Studio gate passed (2026-12-19)** for tested build `3b7e950` / VST3
  bundle `2026-12-19T11:02:32Z` at 44.1/48 kHz, buffer 2048; CLAP, 384 kHz, 64/512 buffers,
  96 kHz step, §7 hostile input and the current post-review bundle remain UNVERIFIED.
  `clap-validator` is run manually (green for current bundle: 33/0/0/11).
- **GUI interactions beyond knobs** - slider click/drag/double-click and `-inf` badge have
  egui tests; analyzer drag clamps, preset-bar clicks and the S/B chips remain manual/manual
  coverage in `MANUAL_TESTS.md`.
- **Host `ParamSetter` wiring in presets** - `src/presets/` tests deterministic P1
  apply (54 balanced begin/set/end gestures) through a fake `ParamSetter`, and flag
  round-trip at the JSON layer; the real GUI-to-host callback path remains a manual test.
- **CI** runs fmt/build/test/bench-compile/clippy on Windows (`.github/workflows/ci.yml`)
  but not clap-validator or the macOS workflow.

## How to run

```shell
cargo test                 # all tests
cargo test --lib           # lib-only (skips binaries)
cargo test --release --test dsp_crossover_sum full_sweep -- --ignored --nocapture
cargo bench                # criterion (see [[Benchmarks]])
```

## Test run record (2026-12-22)

Environment: Rust **1.99.1**, target `x86_64-pc-windows-msvc`.

```
cargo test
running 68 tests   (lib; 67 pass, 1 ignored fixture generator)
running 0 tests    (preview bin)
running 2 tests    (dsp_automation; 2 pass)
running 2 tests    (dsp_block_invariance; 2 pass)
running 5 tests    (dsp_crossover_sum; 4 pass, 1 ignored full_sweep)
running 4 tests    (dsp_gain_ramp; 4 pass)
running 7 tests    (dsp_recovery; 7 pass)
running 4 tests    (dsp_web_transitions; 4 pass)
running 2 tests    (golden; 1 pass, 1 ignored generator)
running 2 tests    (robustness; 2 pass)
running 2 tests    (rt_alloc; 2 pass)
running 0 tests    (doc-tests)
test result: ok. 95 passed; 0 failed; 3 ignored
```

Phase 8 final state (2026-12-22, after the pointer-click focus additions in
`src/gui/widgets/{slider,toggles}.rs`): 95 passed / 0 failed / 3 ignored, golden 1000 cases
green, `cargo bench --no-run` and `cargo test --test golden_dsp` green, fmt and clippy clean.

The explicit release sweep `cargo test --release --test dsp_crossover_sum full_sweep --
--ignored --nocapture` passes (5.85 s, 2026-12-21): 48 kHz analytic/real worst 0.075 dB,
44.1 kHz 0.071 dB, 96 kHz f32 low-split corner 0.370 dB logged separately; T2 98-tone
Mix50 == wet and neutral Delta residual 0. `cargo clippy --all-targets -- -D warnings`
and `cargo fmt --all -- --check` are clean.

## Current benchmark note (2026-12-18: Phase 0)

The Phase 0 re-run adds corrected-path benches (13 cases total) and refreshes the
current numbers: stereo **298.59 ns**, web-on **317.53 ns**, full chain **122.39 ns**
per sample, with Mix 50% 298.16 ns, Delta 298.19 ns, Mix 0% 298.47 ns, muted gain
102.47 ns, active gain ramp 136.98 ns and 512-frame Web-toggle block 166.99 µs
(≈326 ns/sample). Baseline comparison and investigation are in [[Benchmarks]] and
`docs/bench_after.md` §"Re-run after Phase 0 DSP correctness".

## Phase 8 test additions (2026-12-21)

- `params`: count 51 -> 54; 101-step text round-trip sweeps the 3 new formatters; explicit
  text assertions for `env_time_scale`/`env_slow_scale`/`env_curve` at their ends.
- `dsp::chain`: `env_times_identity_matches_legacy_products` (bit-equal to old products at
  1.0/1.0) and `env_times_scales_as_specified` (`time_scale` scales all four, `slow_scale`
  only slow indices).
- `dsp::transientshaper`: 5 new tests - 63 % step response for curve 0 and 1, curve 0
  bit-identity against the original expression, curve 1 divergence/bounds, effective
  coefficient law at block rate, and `TransientProcessor::set_curve` forwarding.
- Golden: new configs `env_time_scale_0p5`, `env_time_scale_2`, `env_curve_1` add 120 cases
  (1000 total); all 880 pre-Phase-8 hashes are byte-identical; `git diff --numstat` on the
  file is 120 added / 0 removed.
- `rt_alloc`: sweeps `env_time_scale` 0.25/4.0, `env_slow_scale` 0.5/4.0 and `env_curve`
  0.0/1.0 in both allocation tests; zero allocations.
- `presets`: `env_shaping_settings_are_saved_and_round_trip` plus legacy default reset in
  the fixture test; deterministic P1 recall now emits 54 balanced gestures.
- GUI: slider keyboard test (Arrows/Home) and focused toggle/accordion Space test; final
  focus pass adds click-to-focus + focus-lock tests (`slider_click_focuses_and_arrow_keys_adjust`,
  `slider_arrows_keep_focus_among_neighbors`, `pointer_click_focuses_toggle_and_header_for_keyboard`).
- Bench: `transient_shaper_process_sample_curve1` (15th case) measures the linear-slew
  follower at 10.71 ns, equal to the 10.70 ns exponential case.

## Phase 7 test additions (2026-12-21)

- `dsp::chain` adds 3 tests: transfer table/bounds/monotonicity (incl. 1e30 and denormals),
  hard-path bit-identity (`clip_soft` off, knee 0, `safety_clip` off) via `to_bits()`,
  and soft-clip ceiling/sign behavior.
- `robustness` matrices loop hard and soft clipping; `rt_alloc` exercises the soft path
  and alternates two clip configs; `benches/dsp_benchmarks.rs` adds
  `full_process_stereo_sample_soft_clip` (14th case).
- `presets` adds clip keys round-trip and verifies legacy 41-key fixtures restore the four
  clip defaults; `gui::widgets` adds `slider_disabled_ignores_pointer`.

## Phases 0 test additions (2026-12-18)

- Phase 0 `tests/dsp_correctness.rs` T1–T9 (split on 2026-12-20 into the six `tests/dsp_*.rs`
  files above with shared helpers in `tests/common/mod.rs`): T1 flatness, T2 Mix/Delta,
  T3 recovery, T4 block invariance, T5 Web, T6 in `presets.rs`, T7 automation
  ceilings/characterization, T8 RT allocation/benches, T9 gain mute/ramp.
- `tests/rt_alloc.rs` expanded to 2 tests with gain mute sweeps, invalid samples, rapid
  Web reversals, flags, compensation, mono/stereo: zero allocations.
- `benches/dsp_benchmarks.rs` adds corrected-path benches near the existing full-process
  bench: `mix50`, `mix0`, `delta`, `gain_muted`, `gain_ramp`, `block512_web_toggle`.

## Related

[[Benchmarks]] · [[Known Bugs and Technical Debt]] · [[Development Workflow]] ·
[[Current Priorities]]
