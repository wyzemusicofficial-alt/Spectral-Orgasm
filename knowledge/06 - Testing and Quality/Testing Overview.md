---
title: Testing Overview
role: quality
verification: verified
verified_on: 2026-11-12
test_run: "2026-11-12 — cargo test PASS: 20 passed, 0 failed, 0 ignored (rustc 1.99.1, x86_64-pc-windows-msvc); re-run after the GUI-scale feature, 20/20"
bench_run: "2026-11-10 — 7 criterion cases measured with corrected (black_box) dB args; numbers + headroom in [[Benchmarks]]"
sources: [src/dsp/transientshaper.rs, src/dsp/combfilter.rs, src/dsp/biquad.rs, src/presets.rs, src/gui/widgets.rs, src/gui/settings.rs, .github/workflows/]
---

# Testing Overview

What test coverage exists, what it proves, and what it doesn't. Verified against source
2026-11-12. **`cargo test` was executed on this machine on 2026-11-12: all 20 tests
passed** (see "Test run record" at the bottom).

## Existing unit tests (all inline `#[cfg(test)]`, run via `cargo test`)

| Module | Test | What it asserts |
|---|---|---|
| `dsp::transientshaper` | `test_envelope_follower` | impulse raises envelope into (0,1]; subsequent sample decays |
| `dsp::transientshaper` | `test_transient_processor` | silence → 0 out; `process(1.0, 6 dB, 0)` stays ≥ 0.9 |
| `dsp::combfilter` | `test_comb_filter_basic` | impulse through comb stays finite |
| `dsp::combfilter` | `test_no_runaway` | 10 000 samples @ fb 0.9 → every output `|·| < 20` |
| `dsp::combfilter` | `fractional_delay_is_linearly_interpolated` | 2.5-sample delay splits the impulse 0.5 / 0.5 across taps 2 and 3 (× feedback) |
| `dsp::combfilter` | `delay_change_glides_instead_of_jumping` | target change leaves `delay_current` untouched, then converges monotonically |
| `dsp::combfilter` | `maximum_delay_fits_at_384_khz` | 50 ms @ 384 kHz → echo at sample 19 200 |
| `dsp::combfilter` | `sample_rate_change_preserves_delay_time` | 5 ms @ 44.1 kHz → 480 samples @ 96 kHz |
| `dsp::combfilter` | `invalid_delay_and_rate_are_ignored` | NaN delay / 0 Hz rate are no-ops |
| `dsp::biquad` | `test_linkwitz_riley_flat_response` | `|low + high − input| < 0.5` at 1 kHz (LR all-pass intent) |
| `dsp::biquad` | `test_biquad_stability` | 10 000 samples through LP → all finite |
| `presets` | `test_preset_roundtrip` | JSON contains name/param IDs/version; deserializes equal |
| `presets` | `test_sanitize_filename` | 4 sanitization cases (slashes, bad chars, trim) |
| `presets` | `test_clean_preset_matches_factory_defaults` | Clean carries **every** param at default |
| `presets` | `test_clean_preset_roundtrips_through_json` | Clean survives save/load |
| `presets` | `test_ensure_clean_preset_seeds_and_never_overwrites` | seed once; user's file wins |
| `gui::widgets` | `right_click_resets_knob_to_default` | right-click on a knob writes the param default |
| `gui::widgets` | `double_click_resets_knob_to_default` | double-click resets the knob to default |
| `gui::widgets` | `primary_drag_still_changes_the_knob` | left-drag changes the knob value |
| `gui::widgets` | `right_drag_does_not_move_the_knob` | right-drag does not move the value (reserved for reset) |
| `gui::settings` | `test_round_trip` | `save_to` → `load_from` yields an equal `UiSettings` |
| `gui::settings` | `test_missing_file_uses_default` | absent `ui.json` → `load` errors, default is 100 % |
| `gui::settings` | `test_malformed_file_is_rejected` | non-JSON file is rejected (caller falls back to default) |
| `gui::settings` | `test_scale_is_clamped` | 0.1 → 50 %, 0.5 kept, 9.0 → 200 %, NaN/∞ → 100 % |
| `gui::settings` | `test_out_of_range_file_value_is_clamped` | on-disk `{"scale": 42.0}` loads as 200 % |

**20 tests total** (confirmed by the 2026-11-12 run).

## Benchmarks (performance, not correctness)

See [[Benchmarks]] — criterion, 7 measured cases (shaper steady/param-change, crossover,
comb, one-channel chain, full stereo process web-off/web-on). **Measured 2026-11-10** with
corrected methodology (`black_box` dB args, so the conversion is not constant-folded):
full stereo process ≈ 463 ns/sample ⇒ ≈ 2 % of a core at 44.1 kHz, analyzed there.

## Verified coverage gaps (proposal: add as you touch these areas)

- **No test for `SpectralProcessor`/`ChannelProcessor` glue** — mix math, Delta
  (`wet−dry`), output gain, ±1/±2 clamps, mono path, DC blocker equation: untested.
- **No sample-rate-change test** — `update_sample_rate` fan-out (coeff/delay
  preservation) untested.
- **No cross-block/state-reset test** — `reset()` completeness, envelope state after
  silence gap (the "first transient after silence" claim is untested).
- **No RT-safety check** — nothing asserts allocation-free `process()`
  ([[Threading and Real-Time Safety]]).
- **No integration/DAW smoke test**, no plugin-load validation (e.g. validate bundle
  with a pluginval-style tool — none configured).
- **No CI** running any of the above: only `.github/workflows/build-macos.yml`
  (manual dispatch, macOS CLAP build). See tech-debt #6.
- GUI logic: knob interactions **are** tested (4 widget tests); analyzer drag clamps and
  preset-bar interactions have no automated tests.

## How to run

```shell
cargo test                 # unit tests
cargo test --lib           # lib-only (skips bins)
cargo bench                # criterion (see Benchmarks)
```

## ✅ Test run record (2026-11-12)

Environment: Rust **1.99.1**, target `x86_64-pc-windows-msvc`, VS 2022 Community with
the `VCTools` workload + Windows SDK.

```
cargo test
running 20 tests
… (all listed tests above) …
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
running 0 tests   (doc-tests / bins: none)
test result: ok. 0 passed; 0 failed; 0 ignored
EXIT: 0
```

Previous run 2026-11-10: 15 passed (same command, before the GUI-scale feature added the
five `gui::settings` tests). The last **bundle** build is 2026-11-12
(`cargo xtask bundle spectral_orgasm --release`, both artifacts 7.7 MB).

**Benchmarks were run on this machine on 2026-11-10**: 7 criterion cases with corrected
methodology (`black_box` dB args); results + headroom in [[Benchmarks]]. Still **not**
done: a DAW load/bundle smoke test performed by an agent, or a controlled in-DAW A/B —
plugin load has only been observed via owner-supplied FL Studio screenshots.

## Related

[[Benchmarks]] · [[Known Bugs and Technical Debt]] · [[Development Workflow]] ·
[[Current Priorities]]
