# Verification gates — after hardening

- Date: 2026-12-14 (final run; first gate pass 2026-12-13)
- Branch: `gui-neon` (contains Phases 0-3, CLAP fixes and GUI neon work)
- Machine: Intel Core i9-10850K, 3.60 GHz · Windows 11 Pro
- Toolchain: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, stable-x86_64-pc-windows-msvc
- Benchmark command: `cargo bench --bench dsp_benchmarks`

## Gate results

| Gate | Command | Result |
|---|---|---|
| Clippy | `cargo clippy --all-targets -- -D warnings` | **pass**, no warnings |
| Tests | `cargo test` | **pass**, 35 passed / 0 failed / 2 ignored (fixture + golden generators) |
| Bench compile | `cargo bench --bench dsp_benchmarks --no-run` | **pass** |
| Benchmarks | `cargo bench --bench dsp_benchmarks` | table below |
| Bundle | `cargo xtask bundle spectral_orgasm --release` | **pass**, both `target/bundled/` artifacts timestamped 2026-12-14 23:03 |
| Preview | `cargo build --release --bin preview` + launch | **pass**, window process stayed alive (pid confirmed, then closed) |
| CLAP host | `clap-validator validate --json` | **33 success / 0 failed / 0 warnings / 11 skipped** |

## Benchmarks vs `docs/bench_baseline.md`

Absolute means (criterion 95 % CI; lower is better):

| Bench | Pre-hardening | After B1 | **Final run** | vs pre | vs B1 |
|---|---:|---:|---:|---:|---:|
| `transient_shaper_process_sample` | 10.610 ns | 9.862 ns | **8.9505 ns** | −15.6 % | −9.2 % |
| `transient_shaper_process_sample_param_change` | 34.787 ns | 34.250 ns | **29.938 ns** | −13.9 % | −12.6 % |
| `crossover_process_sample` | 17.879 ns | 17.035 ns | **15.548 ns** | −13.0 % | −8.7 % |
| `comb_filter_process_sample` | 2.1496 ns | 2.6934 ns | **2.4959 ns** | +16.1 % | −7.3 % |
| `full_processing_chain` | 183.00 ns | 175.82 ns | **169.79 ns** | −7.2 % | −3.4 % |
| `full_process_stereo_sample` | 481.70 ns | 466.33 ns | **452.51 ns** | −6.1 % | −3.0 % |
| `full_process_stereo_sample_web` | 496.60 ns | 492.27 ns | **472.08 ns** | −4.9 % | −4.1 % |

The CI half-widths in this run are ~1 % of the mean (e.g. stereo 450.92–454.70 ns). An earlier
post-hardening run on the same machine measured 9.87 / 32.16 / 17.20 / 2.77 / 179.5 / 471.1 /
501.9 ns, i.e. several percent slower across every bench. That spread is machine/thermal variance,
not a code difference between the runs: the only source change between them is replacing
`unwrap()` with `get_mut(..)` guards in `Plugin::process`, which is not on the benchmark path.
The conservative reading is "no regression vs pre-hardening"; the exact percentage is not stable
at the sub-5 % level on this machine.

Interpretation:

- The full stereo chain is 6.1 % faster than pre-hardening in this run, and was 2.2 % faster in the
  earlier run. Both are within or below the baseline.
- The single-comb micro-bench is +16 % here (+29 % in the earlier run), the documented B1
  trade-off: fractional-delay interpolation always runs for the 5 ms default delay. It is below
  the B1 reference in this run.
- Criterion's own "change" column compares to the stored B1 run, not `bench_baseline.md`, so its
  "regressed"/"improved" wording is not used as the comparison here.
- Denormal cost is handled by enabling nice-plug's `unsafe_flush_denormals` feature
  (`process_wrapper` sets FTZ, see `vendor/nice-plug-0.3.0/PATCHES.md`); clap-validator's
  `process-audio-denormals` changed from a 13.65× warning to success. No DSP change was needed.

## Notes

- `full_process_stereo_sample` excludes `prepare_block` and the rtrb analyzer push, as in the
  baseline.
- The preview launch is a smoke test only (window opens and stays alive); no screenshot
  comparison is part of this gate.
- CLAP validation was re-run after the vendored state-load patch was tightened to slice
  `spare_capacity_mut()` to the declared length; results are unchanged (33/0/0/11).

## Re-run after per-band solo/bypass (2026-12-15)

Same machine, toolchain and commands, on the tree that adds proposal 02 (six bool params,
15 ms routing crossfade, S/B chips):

| Gate | Result |
|---|---|
| Clippy | **pass**, no warnings |
| Tests | **pass**, 41 passed / 0 failed / 2 ignored |
| Benchmarks | `full_process_stereo_sample` **452.10 ns**, `..._web` **470.70 ns**, `full_processing_chain` **168.94 ns** |
| Golden hashes | 80 lines added, 0 removed — every pre-existing hash unchanged |
| Bundle | **pass**, `target/bundled/` artifacts timestamped 2026-12-15 14:10 |
| Preview | **pass**, window process stayed alive (pid confirmed, then closed) |
| CLAP host | **33 success / 0 failed / 0 warnings / 11 skipped** |

The three chain benchmarks are within ±1 % of the 2026-12-14 run, i.e. the routing check
(`routing_active` false by default) costs nothing measurable on the benchmark path.

## Re-run after Phase 0 DSP correctness (2026-12-18)

Same machine, toolchain and commands, on the Phase 0 DSP correctness tip (`8b6e425` code / `e299e27` docs, SOUND A / PRESET P1 / GAIN M):

| Gate | Result |
|---|---|
| `cargo test` | **pass**, 71 passed / 0 failed / 3 ignored (golden, preset fixture, `full_sweep` generators/sweep) |
| Clippy | **pass**, `cargo clippy --all-targets -- -D warnings` (no warnings) |
| `cargo test --release --test dsp_correctness full_sweep -- --ignored --nocapture` | **pass**, 1 passed / 0 failed; 48 kHz real worst +0.06099 / -0.07512 dB (bound 0.1 dB), 44.1 kHz +0.04320 / -0.07145 dB (bound 0.1 dB), 96 kHz +0.28316 / -0.37010 dB (bound 0.4 dB, f32 low-split corner); 98-tone T2 sweep worst abs(mix50-wet) 0.000e0 dB, worst neutral Delta residual 0.000e0 |
| `cargo bench --bench dsp_benchmarks --no-run` | **pass** |
| Benchmarks (criterion mean, this verification run) | `full_processing_chain` **129.70 ns** (130.05 ns CI) · `full_process_stereo_sample` **324.65 ns** · `full_process_stereo_sample_web` **346.19 ns** · `full_process_stereo_sample_mix50` **318.19 ns** · `full_process_stereo_sample_delta` **308.56 ns** · `full_process_stereo_sample_mix0` **322.01 ns** · `full_process_stereo_sample_gain_muted` **114.20 ns** · `full_process_stereo_sample_gain_ramp` **156.21 ns** · `full_process_stereo_block512_web_toggle` **183.20 us / 512-frame block** |
| Original 4 micro-benches (this run) | `transient_shaper_process_sample` **10.39 ns** · `transient_shaper_process_sample_param_change` **33.24 ns** · `crossover_process_sample` **34.63 ns** · `comb_filter_process_sample` **3.11 ns** |
| Bundle | **pass**, `cargo xtask bundle spectral_orgasm --release`; both `target/bundled/` artifacts fresh 2026-12-19 10:57:12Z (7742464 bytes) |
| Preview | **pass (smoke)**, `cargo run --release --bin preview` stayed alive >12 s, then stopped cleanly on request |
| CLAP host | **33 success / 0 failed / 0 warnings / 11 skipped** (`clap-validator 0.4.1 validate --json`) |

Notes:
- The 23:50 local criterion run earlier in this session recorded lower full-chain numbers
  (full stereo 298.59 ns / web 317.53 ns / chain 122.39 ns; crossover 31.11 ns; shaper 10.02 ns),
  which are the values summarized in the vault benchmark notes. This verification re-run on the
  same machine is warmer/noisier (+7-12% vs that stored run, criterion reported `regressed` vs
  the stored 23:50 baseline) but remains well below the pre-Phase-0 2026-12-15 end-to-end
  baseline (452.10 / 470.70 / 168.94 ns). The isolated crossover micro-bench remains ~2x the
  2026-12-15 value because D5 adds a low-band all-pass and D1 adds per-sample finite guards;
  end-to-end cost is still lower than pre-Phase-0.
- The muted-gain path is materially cheaper (114 ns) because the ramp settles to exact zero;
  the active ramp path (156 ns) is between muted and full.
- Preview smoke test confirms the window process stayed alive; it does not establish GUI
  correctness or DAW behaviour.

## Re-run after Phase 9 stereo detection modes (2026-12-22)

Same machine, toolchain and commands, on the Phase 9 stereo detection working tree
(branch `gui-neon`, base `66c28cf`; proposal 05 / ADR-0015):

| Gate | Result |
|---|---|
| Format | **pass**, `cargo fmt --all -- --check` |
| Clippy | **pass**, `cargo clippy --all-targets -- -D warnings` (no warnings) |
| Tests | **pass**, **103 passed / 0 failed / 3 ignored** (golden 1080 cases, fixture generator, `full_sweep`) |
| Bench compile | **pass**, `cargo bench --no-run` |
| Benchmarks | 17 criterion cases, table below |
| Golden hashes | 80 lines added, 0 removed — all 1000 pre-Phase-9 hashes byte-identical |
| Bundle | **pass**, `cargo xtask bundle spectral_orgasm --release`; CLAP + VST3 + release DLL all 7,825,920 B, 2026-12-22T08:00:33Z, SHA-256 `9368536F9B7493D03E5C0F319F6015474B9C0E2597D83EBEB4FF4AF614E1DB83` (byte-identical) |
| Preview | **pass (smoke)**, release `target/release/preview.exe` stayed alive > 8 s, then stopped |
| CLAP host | **33 success / 0 failed / 0 warnings / 11 skipped** (`clap-validator 0.4.1 validate --json`) |

Criterion slope estimates (95 % CI; the `time:` line value), 44.1 kHz, `rustc 1.99.1`:

| Bench | This run |
|---|---:|
| `transient_shaper_process_sample` | **9.84 ns** |
| `transient_shaper_process_sample_curve1` | **9.93 ns** |
| `transient_shaper_process_sample_param_change` | **31.44 ns** |
| `crossover_process_sample` | **31.36 ns** |
| `comb_filter_process_sample` | **2.81 ns** |
| `full_processing_chain` | **123.14 ns** |
| `full_process_stereo_sample` | **295.87 ns** |
| `full_process_stereo_sample_web` | **322.73 ns** |
| `full_process_stereo_sample_mix50` | **298.47 ns** |
| `full_process_stereo_sample_delta` | **297.44 ns** |
| `full_process_stereo_sample_mix0` | **295.96 ns** |
| `full_process_stereo_sample_gain_muted` | **99.84 ns** |
| `full_process_stereo_sample_soft_clip` | **300.31 ns** |
| `full_process_stereo_sample_gain_ramp` | **138.98 ns** |
| `full_process_stereo_block512_web_toggle` | **166.40 µs / 512-frame block** |
| `full_process_stereo_sample_linked_100` (new) | **436.34 ns** |
| `full_process_stereo_sample_mid_side` (new) | **203.63 ns** |

Notes:
- All 15 pre-existing cases moved down 2–10 % uniformly vs 2026-12-21 (including unchanged
  micro-benches); treat that as machine/thermal state, not a Phase 9 speedup.
- Phase 9 cost report vs the 452.10 ns 2026-12-15 baseline: linked_100 436.34 ns (−3.5 %),
  mid_side 203.63 ns (−55.0 %), independent 295.87 ns (−34.6 %). Same-run comparison:
  linked_100 is +47.5 % vs independent (extra 3-band crossover split + 6 follower updates
  per stereo sample, matching the proposal's detection-cost estimate), mid_side is −31.2 %.
- **Mid/side caveat:** the bench passes `0.5` for both L and R, so `S == 0` and the right
  axis takes the shaper's silence fast path. 203.63 ns is the mid-dominant path (plus M/S
  encode/decode), not a decorrelated-stereo measurement.
- Interactive FL Studio checks for the Phase 9 build are **UNVERIFIED** (owner; see
  `MANUAL_TESTS.md`).

## Re-run after Phase 10 oversampling + latency reporting (2026-12-22)

Same machine, toolchain and commands, on the Phase 10 oversampling working tree
(branch `gui-neon`, base `9638df0`; proposal 04 / ADR-0016):

| Gate | Result |
|---|---|
| Format | **pass**, `cargo fmt --all -- --check` |
| Clippy | **pass**, `cargo clippy --all-targets -- -D warnings` (no warnings) |
| Tests | **pass**, **114 passed / 0 failed / 4 ignored** (golden, fixture generator, `full_sweep`, aliasing gate) |
| Bench compile | **pass**, `cargo bench --no-run` |
| Benchmarks | 19 criterion cases, table below |
| Golden hashes | 80 lines added, 0 removed - all 1080 pre-Phase-10 hashes byte-identical |
| Bundle | **pass**, `cargo xtask bundle spectral_orgasm --release`; CLAP + VST3 + release DLL all 7,830,016 B, 2026-12-22T09:06:26Z, SHA-256 `3227341ADDA8C5DC5C66A12C9CB4325AA5E0CDCF43849177BCE83898F95BB162` (byte-identical) |
| Preview | **pass (smoke)**, release `target/release/preview.exe` stayed alive > 6 s, then stopped |
| CLAP host | **33 success / 0 failed / 0 warnings / 11 skipped** (`clap-validator 0.4.1 validate --json`) |
| Aliasing gate | **pass**, `cargo test --release --test dsp_oversampling aliasing -- --ignored --nocapture` (numbers in `docs/oversampling_measurement.md`) |

Criterion slope estimates (95 % CI; the `time:` line value), 44.1 kHz, `rustc 1.99.1`:

| Bench | This run |
|---|---:|
| `transient_shaper_process_sample` | **9.61 ns** |
| `transient_shaper_process_sample_curve1` | **9.67 ns** |
| `transient_shaper_process_sample_param_change` | **31.73 ns** |
| `crossover_process_sample` | **30.94 ns** |
| `comb_filter_process_sample` | **2.79 ns** |
| `full_processing_chain` | **122.19 ns** |
| `full_process_stereo_sample` | **301.47 ns** |
| `full_process_stereo_sample_web` | **325.50 ns** |
| `full_process_stereo_sample_mix50` | **301.49 ns** |
| `full_process_stereo_sample_delta` | **300.45 ns** |
| `full_process_stereo_sample_mix0` | **302.02 ns** |
| `full_process_stereo_sample_gain_muted` | **103.71 ns** |
| `full_process_stereo_sample_soft_clip` | **300.98 ns** |
| `full_process_stereo_sample_gain_ramp` | **143.11 ns** |
| `full_process_stereo_block512_web_toggle` | **167.29 µs / 512-frame block** |
| `full_process_stereo_sample_linked_100` | **437.84 ns** |
| `full_process_stereo_sample_mid_side` | **205.48 ns** |
| `full_process_stereo_sample_oversample_2x` (new) | **674.27 ns** |
| `full_process_stereo_sample_oversample_4x` (new) | **1331.03 ns** |

Notes:
- Oversampling cost vs same-run default: **2.24x** at 2x (+372.8 ns; resampler + 2x
  internal chain) and **4.42x** at 4x (+1029.6 ns); resampler-only overhead is ~71 ns
  (2x) / ~125 ns (4x) stereo per host sample (proposal estimates 2.1x / 4.1x and
  10-30 ns resampler). Default off pays zero resampler work.
- All pre-existing cases moved only within the usual ±5-10 % machine noise (independent
  301.47 ns vs 295.87 ns on 2026-12-22 earlier); no off-path regression is claimed.
- Phase 10 aliasing gate: safety-clip non-harmonic energy +17.04 / +29.76 dB at 2x/4x;
  Web feedback 0.95 +12 dB +15.59 / +25.95 dB; see `docs/oversampling_measurement.md`.
- Phase 10 interactive FL Studio checks (factor switching/listening, PDC, pre-ringing,
  row-4 layout at 100/150 %) are **UNVERIFIED** (owner; `MANUAL_TESTS.md`).
