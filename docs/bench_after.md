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
