# DSP benchmark baseline — before hardening

- Date: 2026-12-10 18:39 +11:00
- Commit: `91aa7f3` (`chore: checkpoint working tree before hardening`)
- Machine: Intel Core i9-10850K, 10 cores / 20 threads, 3.60 GHz
- OS: Windows 11
- Toolchain: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, stable-x86_64-pc-windows-msvc
- Command: `cargo bench --bench dsp_benchmarks`
- Sample rate in benches: 44.1 kHz
- Criterion baseline history existed from earlier runs, so criterion's `change:` column
  compared against an older machine state; the absolute numbers below are the current
  baseline. Gnuplot was unavailable, so criterion used its plotters backend.

## Absolute means (95 % CI lower/upper)

| Bench | Mean | CI |
|---|---:|---:|
| `transient_shaper_process_sample` | 10.610 ns | 10.467–10.761 |
| `transient_shaper_process_sample_param_change` | 34.787 ns | 34.275–35.357 |
| `crossover_process_sample` | 17.879 ns | 17.648–18.131 |
| `comb_filter_process_sample` | 2.1496 ns | 2.0997–2.2086 |
| `full_processing_chain` | 183.00 ns | 181.16–185.06 |
| `full_process_stereo_sample` | 481.70 ns | 476.86–487.60 |
| `full_process_stereo_sample_web` | 496.60 ns | 492.33–501.76 |

## After B1 (comb interpolation) — 2026-12-12

Same machine/toolchain, `cargo bench --bench dsp_benchmarks` on branch `hardening`
(working tree with `src/dsp/combfilter.rs` B1 changes).

| Bench | Before (2.15 baseline) | After B1 | Delta |
|---|---:|---:|---:|
| `transient_shaper_process_sample` | 10.610 ns | 9.862 ns | −7.1 % |
| `transient_shaper_process_sample_param_change` | 34.787 ns | 34.250 ns | −1.5 % |
| `crossover_process_sample` | 17.879 ns | 17.035 ns | −4.7 % |
| `comb_filter_process_sample` | 2.1496 ns | 2.6934 ns | **+25.3 %** |
| `full_processing_chain` | 183.00 ns | 175.82 ns | −3.9 % |
| `full_process_stereo_sample` | 481.70 ns | 466.33 ns | −3.2 % |
| `full_process_stereo_sample_web` | 496.60 ns | 492.27 ns | −0.9 % |

Interpretation:

- The single-comb micro-bench pays **+0.54 ns** for the second tap load and the lerp.
  A naive version that recomputed the read offset from the gliding f64 value every
  sample measured 5.83 ns (+171 %); caching the integer/fraction in the steady state
  brings it back to 2.69 ns. There is still +25 % on this micro-bench because the delay
  is fractional (5 ms @ 44.1 kHz = 220.5 samples), so the interpolation path always runs.
- The full stereo chain shows **no regression** (web-on −0.9 %, within criterion noise);
  web mode adds 3 combs per channel, and their interpolation cost is negligible against
  the shapers/FFT-free chain. Web-off improved (machine/run variance).
- The other benches also moved by a few percent in the favourable direction without code
  changes, so treat sub-5 % deltas here as run-to-run noise, not a B1 effect.



The readout quoted 463 / 484 ns for full stereo (web off/on), 1.8 ns for the comb,
~17 ns for the crossover and ~9.8 ns for the shaper. Those were from a different run /
machine state. On this machine the same code measures about 4–19 % higher depending on
case. Treat the table above as the before-hardening baseline for later comparisons.

## Notes

- Criterion reports `+8.9 %` on the shaper and `+28.4 %` on the comb versus its stored
  previous baseline; that stored baseline predates this session and is not a change made
  here.
- `full_process_stereo_sample` excludes `prepare_block` and the rtrb analyzer push.
